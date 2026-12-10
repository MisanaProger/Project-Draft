//! Трёхмерный вид: наглядное изображение плоскостей проекций и объектов.
//!
//! Отрисовка сделана средствами 2D-рисовальщика egui: перспективная проекция,
//! сортировка многоугольников по глубине и определение видимости участков
//! прямых, закрытых плоскостями.

use crate::common::*;
use crate::geom::*;
use crate::scene::{AuxGeo, Geo, Id, Scene};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct View3D {
    pub yaw: f64,
    pub pitch: f64,
    pub dist: f64,
    pub target: V3,
    pub fov: f64,
    /// Вид: перспектива или аксонометрия по ГОСТ 2.317 (параллельная проекция).
    pub axo: Axo,
    #[serde(skip)]
    needs_fit: bool,
    /// Запрошен снимок 3D-вида для экспорта и сам снимок.
    #[serde(skip)]
    pub capture: bool,
    #[serde(skip)]
    pub captured: Option<crate::dxf::Capture>,
}

/// Вид в 3D.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axo {
    /// Центральная проекция — свободное вращение.
    #[default]
    Persp,
    /// Прямоугольная изометрия (ГОСТ 2.317): оси x и y под 30° к горизонтали,
    /// коэффициенты искажения по всем осям равны (≈ 0,82).
    Iso,
    /// Прямоугольная диметрия (ГОСТ 2.317): ось x под 7°10′, ось y под 41°25′ к
    /// горизонтали; коэффициенты искажения x, z ≈ 0,94, y ≈ 0,47.
    Dim,
}

impl Axo {
    pub const ALL: [Axo; 3] = [Axo::Persp, Axo::Iso, Axo::Dim];
    pub fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            Axo::Persp => "перспектива (вращение)",
            Axo::Iso => "изометрия (ГОСТ 2.317)",
            Axo::Dim => "диметрия (ГОСТ 2.317)",
        })
    }
    /// Направление взгляда (от наблюдателя к сцене) для аксонометрии. Ось x на
    /// изображении уходит влево вниз, y — вправо вниз, z — вверх.
    fn dir(self) -> Option<V3> {
        match self {
            Axo::Persp => None,
            Axo::Iso => Some(V3::new(-1.0, -1.0, -1.0).normalized()),
            // |f_x| = |f_z| = 1/3, |f_y| = √7/3: коэффициенты √(1 − f²) = 0,94 и 0,47
            Axo::Dim => Some(V3::new(-1.0, -(7f64).sqrt(), -1.0) / 3.0),
        }
    }
}

impl Default for View3D {
    fn default() -> Self {
        Self {
            yaw: 62f64.to_radians(),
            pitch: 24f64.to_radians(),
            dist: 300.0,
            target: V3::new(40.0, 30.0, 30.0),
            fov: 40f64.to_radians(),
            axo: Axo::Persp,
            needs_fit: true,
            capture: false,
            captured: None,
        }
    }
}

struct Cam {
    eye: V3,
    r: V3,
    u: V3,
    f: V3,
    focal: f64,
    center: Pos2,
}

const NEAR: f64 = 1.0;

impl Cam {
    fn to_cam(&self, p: V3) -> V3 {
        let c = p - self.eye;
        V3::new(c.dot(self.r), c.dot(self.u), c.dot(self.f))
    }
    fn screen(&self, c: V3) -> Pos2 {
        Pos2::new(
            self.center.x + (c.x * self.focal / c.z) as f32,
            self.center.y - (c.y * self.focal / c.z) as f32,
        )
    }
    fn point(&self, p: V3) -> Option<Pos2> {
        let c = self.to_cam(p);
        (c.z > NEAR).then(|| self.screen(c))
    }
    fn depth(&self, p: V3) -> f64 {
        (p - self.eye).dot(self.f)
    }
    fn seg(&self, a: V3, b: V3) -> Option<(Pos2, Pos2)> {
        let mut ca = self.to_cam(a);
        let mut cb = self.to_cam(b);
        if ca.z <= NEAR && cb.z <= NEAR {
            return None;
        }
        if ca.z < NEAR {
            ca = ca + (cb - ca) * ((NEAR - ca.z) / (cb.z - ca.z));
        } else if cb.z < NEAR {
            cb = cb + (ca - cb) * ((NEAR - cb.z) / (ca.z - cb.z));
        }
        Some((self.screen(ca), self.screen(cb)))
    }
    fn poly(&self, pts: &[V3]) -> Option<Vec<Pos2>> {
        pts.iter().map(|p| self.point(*p)).collect()
    }
}

/// Выпуклый многоугольник пользовательской плоскости — заслоняет линии.
struct Occluder {
    pl: Plane3,
    poly: Vec<V3>,
}

impl Occluder {
    fn hides(&self, eye: V3, q: V3) -> bool {
        let dir = q - eye;
        let den = self.pl.n.dot(dir);
        if den.abs() < 1e-12 {
            return false;
        }
        let t = (self.pl.d - self.pl.n.dot(eye)) / den;
        if !(1e-3..0.995).contains(&t) {
            return false;
        }
        let h = eye + dir * t;
        let mut sign = 0.0;
        let n = self.poly.len();
        for i in 0..n {
            let a = self.poly[i];
            let b = self.poly[(i + 1) % n];
            let s = self.pl.n.dot((b - a).cross(h - a));
            if s.abs() < 1e-12 {
                continue;
            }
            if sign == 0.0 {
                sign = s.signum();
            } else if s.signum() != sign {
                return false;
            }
        }
        true
    }
}

impl View3D {
    pub fn fit(&mut self, bx: &Aabb) {
        let (fov, axo, capture) = (self.fov, self.axo, self.capture);
        *self = Self::default();
        self.fov = fov;
        self.axo = axo;
        self.capture = capture;
        self.target = (bx.min + bx.max) * 0.5;
        self.dist = (bx.max - bx.min).len() * 1.45;
        self.needs_fit = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        scene: &Scene,
        geo: &HashMap<Id, Geo>,
        bx: &Aabb,
        st: &Settings,
        selected: &[Id],
        annos: &[crate::measure::MResult],
    ) -> Option<Option<Id>> {
        if self.needs_fit {
            self.fit(bx);
        }
        let resp = ui.interact(rect, ui.scope_id().with("view3d"), Sense::click_and_drag());

        // --- ввод: вращение, панорамирование, масштаб
        // два пальца (планшет): щипок — приближение, сдвиг — панорама
        let touch = ui.input(|i| i.multi_touch()).filter(|t| rect.contains(t.center_pos));
        if let Some(t) = touch {
            let k = self.dist * (self.fov * 0.5).tan() * 2.0 / rect.height() as f64;
            let (r, u, _) = self.basis();
            let d = t.translation_delta;
            self.target = self.target - r * (d.x as f64 * k) + u * (d.y as f64 * k);
            self.dist = (self.dist / t.zoom_delta as f64).clamp(5.0, 50_000.0);
        }
        let pan = resp.dragged_by(egui::PointerButton::Secondary)
            || resp.dragged_by(egui::PointerButton::Middle)
            || (resp.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift));
        if touch.is_some() {
        } else if pan {
            let d = resp.drag_delta();
            let k = self.dist * (self.fov * 0.5).tan() * 2.0 / rect.height() as f64;
            let (r, u, _) = self.basis();
            self.target = self.target - r * (d.x as f64 * k) + u * (d.y as f64 * k);
        } else if resp.dragged_by(egui::PointerButton::Primary) && self.axo != Axo::Persp {
            // в аксонометрии направление взгляда задано — ЛКМ сдвигает вид
            let d = resp.drag_delta();
            let k = self.dist * (self.fov * 0.5).tan() * 2.0 / rect.height() as f64;
            let (r, u, _) = self.basis();
            self.target = self.target - r * (d.x as f64 * k) + u * (d.y as f64 * k);
        } else if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            self.yaw -= d.x as f64 * 0.008;
            self.pitch = (self.pitch + d.y as f64 * 0.008).clamp(-1.55, 1.55);
        }
        if resp.hovered() && touch.is_none() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let k = (-scroll as f64 * 0.0015).exp() / zoom as f64;
            self.dist = (self.dist * k).clamp(5.0, 50_000.0);
        }
        if resp.double_clicked() {
            self.fit(bx);
        }

        let (r, u, f) = self.basis();
        // аксонометрия — параллельная проекция: наблюдатель очень далеко, масштаб — как
        // у перспективы в точке цели
        let px_per_unit = rect.height() as f64 * 0.5 / ((self.fov * 0.5).tan() * self.dist);
        let far = 1e5;
        let cam = if self.axo == Axo::Persp {
            Cam { eye: self.target - f * self.dist, r, u, f, focal: rect.height() as f64 * 0.5 / (self.fov * 0.5).tan(), center: rect.center() }
        } else {
            Cam { eye: self.target - f * far, r, u, f, focal: px_per_unit * far, center: rect.center() }
        };

        let painter = ui.painter_at(rect);
        let layer = painter.layer_id();
        let first_shape = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
        painter.rect_filled(rect, 0.0, themed(Color32::from_rgb(244, 246, 250), Color32::from_rgb(26, 28, 34)));
        let font = FontId::proportional(14.0);
        let text = |pos: Pos2, anchor: Align2, t: String, font: FontId, col: Color32| {
            ui.ctx()
                .fonts_mut(|fv| Shape::text(fv, pos, anchor, t, font, col))
        };

        // --- плоскости проекций
        let (lo, hi) = (bx.min, bx.max);
        let p1 = vec![
            V3::new(lo.x, lo.y, 0.0),
            V3::new(hi.x, lo.y, 0.0),
            V3::new(hi.x, hi.y, 0.0),
            V3::new(lo.x, hi.y, 0.0),
        ];
        let p2 = vec![
            V3::new(lo.x, 0.0, lo.z),
            V3::new(hi.x, 0.0, lo.z),
            V3::new(hi.x, 0.0, hi.z),
            V3::new(lo.x, 0.0, hi.z),
        ];
        let p3 = vec![
            V3::new(0.0, lo.y, lo.z),
            V3::new(0.0, hi.y, lo.z),
            V3::new(0.0, hi.y, hi.z),
            V3::new(0.0, lo.y, hi.z),
        ];
        let mut base: Vec<(Vec<V3>, Color32, &str)> = vec![
            (p1, Color32::from_rgba_unmultiplied(120, 160, 220, 50), "π₁"),
            (p2, Color32::from_rgba_unmultiplied(120, 200, 140, 50), "π₂"),
        ];
        if st.show_p3 {
            base.push((p3, Color32::from_rgba_unmultiplied(230, 200, 110, 50), "π₃"));
        }
        base.sort_by(|a, b| {
            let da = cam.depth(centroid(&a.0));
            let db = cam.depth(centroid(&b.0));
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (poly, col, name) in &base {
            if let Some(sp) = cam.poly(poly) {
                painter.add(Shape::convex_polygon(
                    sp.clone(),
                    *col,
                    Stroke::new(1.0, gray(170)),
                ));
                // подпись в углу плоскости
                let corner = poly[2];
                if let Some(q) = cam.point(corner * 0.92 + centroid(poly) * 0.08) {
                    painter.text(q, Align2::CENTER_CENTER, *name, font.clone(), gray(110));
                }
            }
        }

        // --- оси
        let axes = [
            (V3::new(lo.x, 0.0, 0.0), V3::new(hi.x, 0.0, 0.0), "X"),
            (V3::new(0.0, lo.y, 0.0), V3::new(0.0, hi.y, 0.0), "Y"),
            (V3::new(0.0, 0.0, lo.z), V3::new(0.0, 0.0, hi.z), "Z"),
        ];
        for (a, b, name) in axes {
            if let Some((qa, qb)) = cam.seg(a, b) {
                painter.line_segment([qa, qb], Stroke::new(1.6, axis_color()));
                painter.text(
                    qb + (qb - qa).normalized() * 10.0,
                    Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(16.0),
                    axis_color(),
                );
            }
        }
        if let Some(q) = cam.point(V3::ZERO) {
            painter.text(q + Vec2::new(4.0, 2.0), Align2::LEFT_TOP, "O", font.clone(), axis_color());
        }

        // --- пользовательские плоскости
        let mut occluders: Vec<Occluder> = Vec::new();
        type PlaneItem = (f64, Vec<V3>, Color32, bool, Option<Vec<V3>>);
        let mut planes: Vec<PlaneItem> = Vec::new();
        for o in scene.objects.iter().filter(|o| o.visible && !o.hide3d) {
            if let Some(Geo::Aux(ag)) = geo.get(&o.id) {
                let poly = aux_rect(ag, bx);
                let c = color(o.color);
                // цвет, смешанный с фоном (бледнее основной плоскости)
                let bgc: u16 = if is_dark() { 40 } else { 255 };
                let light = Color32::from_rgb(
                    ((c.r() as u16 + 2 * bgc) / 3) as u8,
                    ((c.g() as u16 + 2 * bgc) / 3) as u8,
                    ((c.b() as u16 + 2 * bgc) / 3) as u8,
                );
                planes.push((cam.depth(centroid(&poly)), poly, light, selected.contains(&o.id), None));
            }
            if let Some(Geo::Plane(pl, pts)) = geo.get(&o.id) {
                let poly = bx.clip_plane(*pl);
                if poly.len() < 3 {
                    continue;
                }
                occluders.push(Occluder { pl: *pl, poly: poly.clone() });
                let tri = (pts.len() >= 3).then(|| pts.clone());
                planes.push((
                    cam.depth(centroid(&poly)),
                    poly,
                    color(o.color),
                    selected.contains(&o.id),
                    tri,
                ));
            }
        }
        planes.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, poly, col, sel, tri) in &planes {
            if let Some(sp) = cam.poly(poly) {
                let fill = with_alpha(*col, if *sel { 85 } else { 55 });
                let border = if *sel {
                    Stroke::new(2.5, SELECT_COLOR)
                } else {
                    Stroke::new(1.2, with_alpha(*col, 200))
                };
                painter.add(Shape::convex_polygon(sp, fill, border));
            }
            if let Some(tri) = tri
                && let Some(sp) = cam.poly(tri)
            {
                painter.add(Shape::convex_polygon(
                    sp,
                    with_alpha(*col, 70),
                    Stroke::new(1.0, *col),
                ));
            }
        }

        // --- поверхности: затенённая сетка, треугольники от дальних к ближним
        {
            let mut tris: Vec<(f64, [Pos2; 3], Color32)> = Vec::new();
            for o in scene.objects.iter().filter(|o| o.visible && !o.hide3d) {
                let Some(all) = geo.get(&o.id).and_then(crate::sections::solid_tris) else { continue };
                let base = color(o.color);
                let sel = selected.contains(&o.id);
                for tri in all {
                    let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
                    if n.len() < 1e-12 {
                        continue;
                    }
                    let (Some(a), Some(b), Some(c)) = (cam.point(tri[0]), cam.point(tri[1]), cam.point(tri[2])) else {
                        continue;
                    };
                    let k = 0.45 + 0.55 * n.normalized().dot(cam.f).abs() as f32;
                    let shade = |v: u8| (v as f32 * k).min(255.0) as u8;
                    let col = Color32::from_rgba_unmultiplied(
                        shade(base.r()),
                        shade(base.g()),
                        shade(base.b()),
                        if sel { 230 } else { 200 },
                    );
                    let depth = cam.depth((tri[0] + tri[1] + tri[2]) / 3.0);
                    tris.push((depth, [a, b, c], col));
                }
            }
            tris.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut mesh = egui::Mesh::default();
            for (_, t, c) in tris {
                let base = mesh.vertices.len() as u32;
                for p in t {
                    mesh.colored_vertex(p, c);
                }
                mesh.add_triangle(base, base + 1, base + 2);
            }
            painter.add(Shape::mesh(mesh));
        }

        let eye = cam.eye;
        let hidden = |q: V3| occluders.iter().any(|oc| oc.hides(eye, q));

        // Отрезок, разбитый на участки с учётом видимости.
        let draw_vis = |a: V3, b: V3, stroke: Stroke, out: &mut Vec<Shape>| {
            const N: usize = 48;
            let mut run_start = 0usize;
            let mut run_hidden = hidden(a + (b - a) * (0.5 / N as f64));
            let flush = |i0: usize, i1: usize, hid: bool, out: &mut Vec<Shape>| {
                let pa = a + (b - a) * (i0 as f64 / N as f64);
                let pb = a + (b - a) * (i1 as f64 / N as f64);
                if let Some((qa, qb)) = cam.seg(pa, pb) {
                    if hid {
                        if st.show_hidden {
                            out.extend(Shape::dashed_line(
                                &[qa, qb],
                                Stroke::new(1.0, with_alpha(stroke.color, 150)),
                                5.0,
                                4.0,
                            ));
                        }
                    } else {
                        out.push(Shape::line_segment([qa, qb], stroke));
                    }
                }
            };
            for i in 1..N {
                let h = hidden(a + (b - a) * ((i as f64 + 0.5) / N as f64));
                if h != run_hidden {
                    flush(run_start, i, run_hidden, out);
                    run_start = i;
                    run_hidden = h;
                }
            }
            flush(run_start, N, run_hidden, out);
        };

        let mut shapes: Vec<Shape> = Vec::new();
        let mut top: Vec<Shape> = Vec::new();
        let mut hits: Vec<(Pos2, Option<Pos2>, Id)> = Vec::new();
        let thin = |c: Color32| Stroke::new(1.0, with_alpha(c, 170));
        let projections = |p: V3| -> Vec<V3> {
            let mut v = vec![V3::new(p.x, p.y, 0.0), V3::new(p.x, 0.0, p.z)];
            if st.show_p3 {
                v.push(V3::new(0.0, p.y, p.z));
            }
            v
        };

        for o in scene.objects.iter().filter(|o| o.visible && !o.hide3d) {
            let Some(g) = geo.get(&o.id) else { continue };
            let col = color(o.color);
            let sel = selected.contains(&o.id);
            match g {
                Geo::Point(p) => {
                    let p = *p;
                    if st.show_3d_projections {
                        let pr = projections(p);
                        for (i, q) in pr.iter().enumerate() {
                            if let Some((a, b)) = cam.seg(p, *q) {
                                shapes.extend(Shape::dashed_line(&[a, b], thin(link_color()), 4.0, 3.0));
                            }
                            if let Some(s) = cam.point(*q) {
                                top.push(Shape::circle_filled(s, 2.6, with_alpha(col, 200)));
                                if st.show_labels {
                                    top.push(text(
                                        s + Vec2::new(4.0, -2.0),
                                        Align2::LEFT_BOTTOM,
                                        sub(&o.name, i as u8 + 1),
                                        FontId::proportional(12.0),
                                        with_alpha(col, 220),
                                    ));
                                }
                            }
                        }
                        // ломаные связи с осями: A1 → Ax ← A2
                        let ax = V3::new(p.x, 0.0, 0.0);
                        for q in [pr[0], pr[1]] {
                            if let Some((a, b)) = cam.seg(q, ax) {
                                shapes.extend(Shape::dashed_line(&[a, b], thin(link_color()), 3.0, 3.0));
                            }
                        }
                    }
                    if let Some(s) = cam.point(p) {
                        let hid = hidden(p);
                        if sel {
                            top.push(Shape::circle_filled(s, 9.0, with_alpha(SELECT_COLOR, 120)));
                        }
                        let c = if hid { with_alpha(col, 110) } else { col };
                        top.push(Shape::circle_filled(s, 4.5, c));
                        top.push(Shape::circle_stroke(s, 4.5, Stroke::new(1.0, Color32::WHITE)));
                        hits.push((s, None, o.id));
                        if st.show_labels {
                            top.push(text(
                                s + Vec2::new(6.0, -5.0),
                                Align2::LEFT_BOTTOM,
                                o.name.clone(),
                                font.clone(),
                                c,
                            ));
                        }
                    }
                }
                Geo::Segment(..) | Geo::Line(_) => {
                    let ends = match g {
                        Geo::Segment(a, b) => Some((*a, *b)),
                        Geo::Line(l) => bx.clip_line(*l),
                        _ => None,
                    };
                    let Some((a, b)) = ends else { continue };
                    if st.show_3d_projections {
                        let (pa, pb) = (projections(a), projections(b));
                        for i in 0..pa.len() {
                            if let Some((qa, qb)) = cam.seg(pa[i], pb[i]) {
                                shapes.push(Shape::line_segment([qa, qb], thin(col)));
                            }
                        }
                    }
                    if sel && let Some((qa, qb)) = cam.seg(a, b) {
                        shapes.push(Shape::line_segment(
                            [qa, qb],
                            Stroke::new(7.0, with_alpha(SELECT_COLOR, 110)),
                        ));
                    }
                    draw_vis(a, b, Stroke::new(if sel { 3.0 } else { 2.0 }, col), &mut shapes);
                    if let Some((qa, qb)) = cam.seg(a, b) {
                        hits.push((qa, Some(qb), o.id));
                        if st.show_labels {
                            let at = qb + (qa - qb).normalized() * 14.0
                                + (qb - qa).normalized().rot90() * 9.0;
                            top.push(text(at, Align2::CENTER_CENTER, o.name.clone(), font.clone(), col));
                        }
                    }
                }
                Geo::Plane(pl, _) => {
                    if st.show_traces || matches!(o.def, crate::scene::Def::PlaneTraces { .. }) {
                        let mut tr = vec![V3::Z, V3::Y];
                        if st.show_p3 {
                            tr.push(V3::X);
                        }
                        for n in tr {
                            if let Some(t) = intersect_planes(*pl, Plane3 { n, d: 0.0 })
                                && let Some((a, b)) = bx.clip_line(t)
                                && let Some((qa, qb)) = cam.seg(a, b)
                            {
                                shapes.push(Shape::line_segment([qa, qb], Stroke::new(1.6, col)));
                            }
                        }
                    }
                    let poly = bx.clip_plane(*pl);
                    if let Some(sp) = cam.poly(&poly) {
                        for i in 0..sp.len() {
                            hits.push((sp[i], Some(sp[(i + 1) % sp.len()]), o.id));
                        }
                        if st.show_labels && !sp.is_empty() {
                            let c = sp.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / sp.len() as f32;
                            let at = (sp[0].to_vec2() * 0.3 + c * 0.7).to_pos2();
                            top.push(text(at, Align2::CENTER_CENTER, o.name.clone(), FontId::proportional(16.0), col));
                        }
                    }
                }
                Geo::Curve(..) | Geo::Curves(..) => {
                    for (pts, closed) in g.parts().unwrap_or_default() {
                        let mut p = pts.to_vec();
                        if closed && !p.is_empty() {
                            p.push(p[0]);
                        }
                        if st.show_3d_projections {
                            for pp in [V3::new(1.0, 1.0, 0.0), V3::new(1.0, 0.0, 1.0)] {
                                let q: Vec<Pos2> = p
                                    .iter()
                                    .filter_map(|v| cam.point(V3::new(v.x * pp.x, v.y * pp.y, v.z * pp.z)))
                                    .collect();
                                shapes.push(Shape::line(q, thin(col)));
                            }
                        }
                        let q: Vec<Pos2> = p.iter().filter_map(|v| cam.point(*v)).collect();
                        if sel {
                            shapes.push(Shape::line(q.clone(), Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
                        }
                        shapes.push(Shape::line(q.clone(), Stroke::new(2.0, col)));
                        for w in q.windows(2) {
                            hits.push((w[0], Some(w[1]), o.id));
                        }
                        if st.show_labels && q.len() > 4 {
                            top.push(text(q[q.len() / 5] + Vec2::new(6.0, -6.0), Align2::LEFT_BOTTOM, o.name.clone(), font.clone(), col));
                        }
                    }
                }
                Geo::Surface(sg) => {
                    let dark = Color32::from_rgb(
                        (col.r() as f32 * 0.6) as u8,
                        (col.g() as f32 * 0.6) as u8,
                        (col.b() as f32 * 0.6) as u8,
                    );
                    for line in sg.boundaries() {
                        let q: Vec<Pos2> = line.iter().filter_map(|v| cam.point(*v)).collect();
                        shapes.push(Shape::line(q.clone(), Stroke::new(if sel { 3.0 } else { 1.8 }, dark)));
                        for w in q.windows(2) {
                            hits.push((w[0], Some(w[1]), o.id));
                        }
                    }
                    if st.show_generators {
                        for (a, b) in sg.generators(16) {
                            if let Some((qa, qb)) = cam.seg(a, b) {
                                shapes.push(Shape::line_segment([qa, qb], Stroke::new(0.8, with_alpha(dark, 150))));
                            }
                        }
                    }
                    if st.show_labels
                        && let Some(p) = sg.grid.first().and_then(|r| r.last())
                        && let Some(q) = cam.point(*p)
                    {
                        top.push(text(q + Vec2::new(6.0, -6.0), Align2::LEFT_BOTTOM, o.name.clone(), FontId::proportional(16.0), dark));
                    }
                }
                Geo::Poly(pg) => {
                    let dark = Color32::from_rgb(
                        (col.r() as f32 * 0.5) as u8,
                        (col.g() as f32 * 0.5) as u8,
                        (col.b() as f32 * 0.5) as u8,
                    );
                    for (a, b) in pg.edges() {
                        if let Some((qa, qb)) = cam.seg(a, b) {
                            shapes.push(Shape::line_segment([qa, qb], Stroke::new(if sel { 3.0 } else { 1.6 }, dark)));
                            hits.push((qa, Some(qb), o.id));
                        }
                    }
                    if st.show_labels
                        && let Some(p) = pg.verts.iter().max_by(|a, b| a.z.total_cmp(&b.z))
                        && let Some(q) = cam.point(*p)
                    {
                        top.push(text(q + Vec2::new(6.0, -6.0), Align2::LEFT_BOTTOM, o.name.clone(), FontId::proportional(16.0), dark));
                    }
                }
                Geo::Sheet(_) => {}
                Geo::Aux(ag) => {
                    let n = scene.aux_index(o.id);
                    let poly = aux_rect(ag, bx);
                    if let Some(sp) = cam.poly(&poly) {
                        hits.push((sp[0], Some(sp[1]), o.id));
                        hits.push((sp[1], Some(sp[2]), o.id));
                        hits.push((sp[2], Some(sp[3]), o.id));
                        hits.push((sp[3], Some(sp[0]), o.id));
                        if st.show_labels {
                            let at = poly[2] * 0.9 + centroid(&poly) * 0.1;
                            if let Some(q) = cam.point(at) {
                                top.push(text(q, Align2::CENTER_CENTER, o.name.clone(), FontId::proportional(15.0), col));
                            }
                        }
                    }
                    // новая ось — линия пересечения с базовой плоскостью
                    if let Some((qa, qb)) = cam.seg(poly[0], poly[1]) {
                        shapes.push(Shape::line_segment([qa, qb], Stroke::new(1.6, axis_color())));
                    }
                    if !st.show_3d_projections {
                        continue;
                    }
                    for other in scene.objects.iter().filter(|x| x.visible) {
                        let oc = color(other.color);
                        match geo.get(&other.id) {
                            Some(Geo::Point(p)) => {
                                let f = ag.foot(*p);
                                if let Some((a, b)) = cam.seg(*p, f) {
                                    shapes.extend(Shape::dashed_line(&[a, b], thin(link_color()), 4.0, 3.0));
                                }
                                if let Some(s) = cam.point(f) {
                                    top.push(Shape::circle_filled(s, 2.6, with_alpha(oc, 200)));
                                    if st.show_labels {
                                        top.push(text(
                                            s + Vec2::new(4.0, -2.0),
                                            Align2::LEFT_BOTTOM,
                                            sub(&other.name, n),
                                            FontId::proportional(12.0),
                                            with_alpha(oc, 220),
                                        ));
                                    }
                                }
                            }
                            Some(Geo::Segment(a, b)) => {
                                if let Some((qa, qb)) = cam.seg(ag.foot(*a), ag.foot(*b)) {
                                    shapes.push(Shape::line_segment([qa, qb], thin(oc)));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Geo::Invalid(_) | Geo::Flat(..) => {}
            }
        }
        mediators(&cam, scene, geo, st, &text, &mut shapes, &mut top);
        painter.extend(shapes);
        painter.extend(top);

        // --- анализ 3D: вспомогательные линии и значения (только в этом виде)
        let mc = MEASURE_COLOR;
        let mut placed: Vec<Rect> = Vec::new();
        for a in annos {
            for (p, q) in &a.lines {
                if let Some((qa, qb)) = cam.seg(*p, *q) {
                    painter.extend(Shape::dashed_line(&[qa, qb], Stroke::new(1.6, mc), 6.0, 3.0));
                }
            }
            if let Some(q) = cam.point(a.at) {
                let galley = painter.layout_no_wrap(a.text.clone(), FontId::proportional(13.0), Color32::WHITE);
                let mut r = Rect::from_min_size(q + Vec2::new(10.0, -24.0), galley.size()).expand(4.0);
                // не перекрывать уже размещённые подписи
                while let Some(o) = placed.iter().find(|o| o.intersects(r)) {
                    r = r.translate(Vec2::new(0.0, o.bottom() - r.top() + 3.0));
                }
                placed.push(r);
                painter.line_segment([q, r.left_bottom()], Stroke::new(1.0, mc));
                painter.rect_filled(r, 4.0, with_alpha(mc, 230));
                painter.galley(r.min + Vec2::splat(4.0), galley, Color32::WHITE);
            }
        }

        // снимок для экспорта: всё нарисованное в 3D (кроме фона и подсказки)
        if std::mem::take(&mut self.capture) {
            let last = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
            let mut shapes = Vec::new();
            let mut texts = Vec::new();
            ui.ctx().graphics_mut(|g| {
                let list = g.entry(layer);
                for i in first_shape.0 + 1..last.0 {
                    list.mutate_shape(egui::layers::ShapeIdx(i), |cs| match &cs.shape {
                        Shape::Text(t) => {
                            let size = t.galley.job.sections.first().map_or(14.0, |s| s.format.font_id.size);
                            let color = t.galley.job.sections.first().map_or(t.fallback_color, |s| s.format.color);
                            texts.push(crate::gost::CapText {
                                pos: t.pos + Vec2::new(0.0, size * 0.85),
                                h: size * 0.68,
                                text: t.galley.job.text.clone(),
                                color,
                                angle: 0.0,
                            });
                        }
                        sh => shapes.push(sh.clone()),
                    });
                }
            });
            self.captured = Some(crate::dxf::Capture {
                o: rect.center(),
                // 1 единица сцены = 1 мм бумаги
                s: px_per_unit as f32,
                page: None,
                color: true,
                shapes,
                texts,
            });
        }
        painter.text(
            rect.left_top() + Vec2::new(8.0, 6.0),
            Align2::LEFT_TOP,
            crate::i18n::tr(match self.axo {
                Axo::Persp => "3D: ЛКМ — вращение, ПКМ/Shift — сдвиг, колесо — масштаб, двойной щелчок — сброс",
                Axo::Iso => "3D: изометрия (ГОСТ 2.317) — ЛКМ/ПКМ — сдвиг, колесо — масштаб",
                Axo::Dim => "3D: диметрия (ГОСТ 2.317) — ЛКМ/ПКМ — сдвиг, колесо — масштаб",
            }),
            FontId::proportional(12.0),
            gray(90),
        );

        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let mut best: Option<(f32, Id)> = None;
            for (a, b, id) in &hits {
                let (d, lim) = match b {
                    None => ((*a - pos).length() - 4.0, 9.0),
                    Some(b) => (seg_dist(pos, *a, *b) + 2.0, 6.0),
                };
                if d < lim && best.is_none_or(|x| d < x.0) {
                    best = Some((d, *id));
                }
            }
            return Some(best.map(|b| b.1));
        }
        None
    }

    fn basis(&self) -> (V3, V3, V3) {
        if let Some(f) = self.axo.dir() {
            // вертикаль — ось z; ось y на изображении — вправо
            let u = (V3::Z - f * f.dot(V3::Z)).normalized();
            let mut r = f.cross(u).normalized();
            if r.dot(V3::Y) < 0.0 {
                r = -r;
            }
            return (r, u, f);
        }
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        let (cy, sy) = (self.yaw.cos(), self.yaw.sin());
        let back = V3::new(cp * cy, cp * sy, sp); // от цели к камере
        let f = -back;
        let r = f.cross(V3::Z).normalized();
        let u = r.cross(f);
        (r, u, f)
    }
}

/// Прямоугольник дополнительной плоскости проекций в пределах рабочего объёма:
/// вдоль новой оси и от базовой плоскости (новая ось) до наибольшей «высоты».
/// Способ посредников: плоскости и сферы-посредники, их сечения обеих
/// поверхностей и найденные точки линии пересечения. Все шаги сразу — посредники
/// бледно; по шагам — текущий посредник целиком, от прежних только точки.
fn mediators(
    cam: &Cam,
    scene: &Scene,
    geo: &HashMap<Id, Geo>,
    st: &Settings,
    text: &dyn Fn(Pos2, Align2, String, FontId, Color32) -> Shape,
    shapes: &mut Vec<Shape>,
    top: &mut Vec<Shape>,
) {
    let acc = Color32::from_rgb(214, 120, 30);
    let font = FontId::proportional(12.0);
    for o in scene.objects.iter().filter(|o| o.visible && !o.hide3d) {
        let crate::scene::Def::SurfInter { a, b, step, .. } = o.def else { continue };
        let Some(r) = crate::mediators::for_object(scene, geo, o.id) else { continue };
        let Ok(bd) = r.as_ref() else { continue };
        let thin = Stroke::new(1.0, with_alpha(acc, 200));
        for (p, q) in &bd.aux {
            if let Some((qa, qb)) = cam.seg(*p, *q) {
                shapes.push(Shape::line_segment([qa, qb], thin));
            }
        }
        for (p, nm) in &bd.marks {
            if let Some(q) = cam.point(*p) {
                top.push(Shape::circle_filled(q, 3.0, acc));
                if st.show_labels {
                    top.push(text(q + Vec2::new(5.0, 4.0), Align2::LEFT_TOP, nm.clone(), font.clone(), acc));
                }
            }
        }
        let oc = |id: Id| color(scene.get(id).map(|x| x.color).unwrap_or([0; 3]));
        let n = bd.steps.len();
        let cnt = if step == 0 || step > n { n } else { step };
        let mut num = 1;
        for (k, s) in bd.steps.iter().take(cnt).enumerate() {
            let cur = step != 0 && k + 1 == cnt;
            if step == 0 || cur {
                let label_at = mediator(cam, s, cur, acc, shapes);
                if st.show_labels
                    && let Some(at) = label_at
                {
                    top.push(text(at, Align2::LEFT_BOTTOM, s.name.clone(), font.clone(), acc));
                }
                for (p, q) in &s.aux {
                    if let Some((qa, qb)) = cam.seg(*p, *q) {
                        shapes.push(Shape::line_segment([qa, qb], Stroke::new(if cur { 1.5 } else { 0.9 }, with_alpha(acc, 210))));
                    }
                }
                if let Some(c) = s.center
                    && let Some(q) = cam.point(c)
                {
                    top.push(Shape::circle_stroke(q, 3.0, Stroke::new(1.3, acc)));
                }
                for (parts, col) in [(&s.sec_a, oc(a)), (&s.sec_b, oc(b))] {
                    for (pts, closed) in parts {
                        let mut q: Vec<Pos2> = pts.iter().filter_map(|p| cam.point(*p)).collect();
                        if *closed && !q.is_empty() {
                            q.push(q[0]);
                        }
                        shapes.push(Shape::line(q, Stroke::new(if cur { 2.0 } else { 1.0 }, with_alpha(col, if cur { 255 } else { 170 }))));
                    }
                }
            }
            let outline = matches!(s.med, crate::mediators::Med::Outline(_));
            for p in &s.pts {
                if let Some(q) = cam.point(*p) {
                    if outline {
                        top.push(Shape::circle_stroke(q, 5.0, Stroke::new(1.5, acc)));
                    }
                    top.push(Shape::circle_filled(q, if s.key { 4.2 } else { 3.4 }, acc));
                    if st.show_labels {
                        top.push(text(q + Vec2::new(5.0, -4.0), Align2::LEFT_BOTTOM, num.to_string(), font.clone(), acc));
                    }
                }
                num += 1;
            }
        }
        if let Some(c) = bd.center
            && let Some(q) = cam.point(c)
        {
            top.push(Shape::circle_stroke(q, 3.6, Stroke::new(1.5, acc)));
            if st.show_labels {
                top.push(text(q + Vec2::new(-5.0, 4.0), Align2::RIGHT_TOP, "O".into(), font.clone(), acc));
            }
        }
    }
}

/// Посредник в 3D: прямоугольник плоскости по габариту сечений или очерк и экватор
/// сферы. Возвращает место подписи.
fn mediator(cam: &Cam, s: &crate::mediators::Step, cur: bool, acc: Color32, shapes: &mut Vec<Shape>) -> Option<Pos2> {
    use crate::mediators::Med;
    let edge = Stroke::new(if cur { 1.6 } else { 0.8 }, with_alpha(acc, if cur { 230 } else { 110 }));
    match s.med {
        Med::Plane(pl) => {
            let pts: Vec<V3> = s.sec_a.iter().chain(&s.sec_b).flat_map(|x| x.0.iter().copied()).chain(s.pts.iter().copied()).collect();
            if pts.is_empty() {
                return None;
            }
            let up = if pl.n.z.abs() < 0.9 { V3::Z } else { V3::X };
            let u = (up - pl.n * up.dot(pl.n)).normalized();
            let v = pl.n.cross(u);
            let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for p in &pts {
                let (x, y) = (p.dot(u), p.dot(v));
                (u0, u1, v0, v1) = (u0.min(x), u1.max(x), v0.min(y), v1.max(y));
            }
            let pad = 6.0;
            let base = pl.n * pl.d;
            let corners = [(u0 - pad, v0 - pad), (u1 + pad, v0 - pad), (u1 + pad, v1 + pad), (u0 - pad, v1 + pad)]
                .map(|(x, y)| base + u * x + v * y);
            let sp = cam.poly(&corners)?;
            let at = sp[2];
            shapes.push(Shape::convex_polygon(sp, with_alpha(acc, if cur { 55 } else { 14 }), edge));
            Some(at)
        }
        Med::Outline(_) => None,
        Med::Sphere(c, r) => {
            let mut at = None;
            for (nrm, w) in [(cam.f, 1.0), (V3::Z, 0.6)] {
                let mut q: Vec<Pos2> = crate::surfaces::circle(c, nrm, r, 96).iter().filter_map(|p| cam.point(*p)).collect();
                if q.is_empty() {
                    continue;
                }
                if at.is_none() {
                    at = q.iter().copied().max_by(|a, b| (a.x - a.y).total_cmp(&(b.x - b.y)));
                }
                q.push(q[0]);
                shapes.push(Shape::line(q, Stroke::new(edge.width * w, edge.color)));
            }
            at
        }
    }
}

fn aux_rect(ag: &AuxGeo, bx: &Aabb) -> Vec<V3> {
    let f = ag.frame;
    let (mut s0, mut s1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut h0, mut h1) = (0.0f64, 0.0f64);
    for c in bx.corners() {
        let (s, h) = f.st(c);
        s0 = s0.min(s);
        s1 = s1.max(s);
        h0 = h0.min(h);
        h1 = h1.max(h);
    }
    // основная часть — по сторону объектов (высоты ≥ 0)
    let h0 = if h1 > 0.0 { 0.0 } else { h0 };
    let at = |s: f64, h: f64| f.point3((s, h));
    vec![at(s0, h0), at(s1, h0), at(s1, h1), at(s0, h1)]
}

fn centroid(p: &[V3]) -> V3 {
    p.iter().fold(V3::ZERO, |s, q| s + *q) / p.len().max(1) as f64
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

#[cfg(test)]
mod axo_tests {
    use super::*;

    /// Угол проекции оси с горизонталью (градусы, вниз — положительный) и её коэффициент.
    fn axis(v: &View3D, e: V3) -> (f64, f64, f64) {
        let (r, u, _) = v.basis();
        let (x, y) = (e.dot(r), e.dot(u));
        ((-y).atan2(x.abs()).to_degrees(), x.hypot(y), x)
    }

    /// Направления осей и коэффициенты искажения по ГОСТ 2.317.
    #[test]
    fn gost_axonometry() {
        let v = View3D { axo: Axo::Iso, ..Default::default() };
        let (ax, kx, sx) = axis(&v, V3::X);
        let (ay, ky, sy) = axis(&v, V3::Y);
        let (az, kz, _) = axis(&v, V3::Z);
        assert!((ax - 30.0).abs() < 1e-9 && (ay - 30.0).abs() < 1e-9, "{ax} {ay}");
        assert!(sx < 0.0 && sy > 0.0, "x — влево, y — вправо");
        assert!((az + 90.0).abs() < 1e-9, "z — вверх");
        for k in [kx, ky, kz] {
            assert!((k - (2.0f64 / 3.0).sqrt()).abs() < 1e-9);
        }
        let v = View3D { axo: Axo::Dim, ..Default::default() };
        let (ax, kx, sx) = axis(&v, V3::X);
        let (ay, ky, sy) = axis(&v, V3::Y);
        let (_, kz, _) = axis(&v, V3::Z);
        // 7°10′ и 41°25′
        assert!((ax - (7.0 + 10.0 / 60.0)).abs() < 0.05, "{ax}");
        assert!((ay - (41.0 + 25.0 / 60.0)).abs() < 0.05, "{ay}");
        assert!(sx < 0.0 && sy > 0.0);
        assert!((kx - 0.943).abs() < 1e-3 && (kz - 0.943).abs() < 1e-3 && (ky - 0.471).abs() < 1e-3);
    }
}
