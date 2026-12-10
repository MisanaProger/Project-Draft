//! Двумерный вид: эпюр Монжа (комплексный чертёж).
//!
//! Принята отечественная система обозначений: ось X направлена влево от
//! начала координат O, фронтальная проекция (x, z) — над осью X,
//! горизонтальная (x, y) — под осью, профильная (y, z) — справа от оси Z.

use crate::common::*;
use crate::geom::*;
use crate::scene::{Def, Geo, Id, Scene};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use crate::visibility::Occluders;
use crate::gost::{CapText, Ln, Style, tagged};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct View2D {
    /// Смещение начала координат O от центра области (в пикселях).
    pub offset: Vec2,
    /// Пикселей на единицу длины.
    pub scale: f32,
    #[serde(skip)]
    pub(crate) drag_point: Option<(Id, Proj)>,
    /// Перетаскиваемая ось доп. плоскости.
    #[serde(skip)]
    drag_axis: Option<Id>,
    /// Запрошен снимок чертежа для экспорта (DXF) и сам снимок.
    #[serde(skip)]
    pub capture: bool,
    #[serde(skip)]
    pub captured: Option<crate::dxf::Capture>,
    #[serde(skip)]
    needs_fit: bool,
    #[serde(skip)]
    last_p3: Option<bool>,
    #[serde(skip)]
    last_sheet: Option<bool>,
    /// Раскладка подписей прошлого кадра: если подписи и линии те же, она не
    /// пересчитывается (наведение мыши, перерисовка без изменений).
    #[serde(skip)]
    label_cache: Option<LabelCache>,
    /// Время последнего изменения масштаба: пока масштаб меняется, подписи
    /// сдвигаются вместе с якорями, а полная раскладка — после паузы.
    #[serde(skip)]
    pub(crate) last_zoom: f64,
    /// Размеры и надписи прошлого кадра (для перетаскивания).
    #[serde(skip)]
    annot_hits: Vec<AnnotHit>,
    /// Перетаскиваемый размер или надпись.
    #[serde(skip)]
    drag_annot: Option<Id>,
}

impl Default for View2D {
    fn default() -> Self {
        Self {
            offset: Vec2::new(150.0, 0.0),
            scale: 3.0,
            drag_point: None,
            drag_axis: None,
            capture: false,
            captured: None,
            needs_fit: true,
            last_p3: None,
            last_sheet: None,
            label_cache: None,
            last_zoom: f64::NEG_INFINITY,
            annot_hits: Vec::new(),
            drag_annot: None,
        }
    }
}

/// Результат щелчка на эпюре.
#[derive(Clone, Copy, Debug)]
pub struct Click2D {
    /// Объект под курсором.
    pub obj: Option<Id>,
    /// Проекция объекта, по которой щёлкнули (π₁, π₂ или π₃).
    pub obj_proj: Option<Proj>,
    /// Поле чертежа, в котором щёлкнули.
    pub proj: Proj,
    /// Координаты в этом поле (с привязкой к шагу).
    pub uv: (f64, f64),
    /// Координаты без привязки.
    pub raw: (f64, f64),
    /// Точка эпюра без привязки (в единицах длины от O, ось y вниз).
    pub epure: (f64, f64),
}

#[derive(Default)]
pub struct Out2D {
    pub click: Option<Click2D>,
    /// Точка, координаты которой изменены перетаскиванием.
    pub moved: Option<(Id, Proj)>,
    /// Прямоугольники подписей ограничений на экране.
    pub note_rects: Vec<(Id, Rect)>,
    /// Щелчок / двойной щелчок по подписи ограничения.
    pub note_click: Option<Id>,
    pub note_double: Option<Id>,
    /// Сдвинута ось доп. плоскости.
    pub axis_moved: bool,
}

/// Какое поле эпюра под экранной точкой.
fn field_at(m: &Mapper, q: Pos2, p3: bool) -> Proj {
    let dx = q.x - m.o.x;
    let dy = q.y - m.o.y;
    if dy <= 0.0 && (dx <= 0.0 || !p3) {
        Proj::V
    } else if dy <= 0.0 {
        Proj::W
    } else {
        Proj::H
    }
}

enum Hit {
    Point(Pos2, Id, Proj, bool),
    Seg(Pos2, Pos2, Id, Proj),
}

struct Mapper {
    o: Pos2,
    s: f32,
}

impl Mapper {
    fn map(&self, pr: Proj, p: V3) -> Pos2 {
        let s = self.s as f64;
        let (dx, dy) = match pr {
            Proj::H => (-p.x * s, p.y * s),
            Proj::V => (-p.x * s, -p.z * s),
            Proj::W => (p.y * s, -p.z * s),
        };
        self.o + Vec2::new(dx as f32, dy as f32)
    }
    /// Точка эпюра (в единицах длины от O, ось y вниз) → экран.
    fn map2(&self, w: (f64, f64)) -> Pos2 {
        self.o + Vec2::new((w.0 * self.s as f64) as f32, (w.1 * self.s as f64) as f32)
    }
    /// Экран → точка эпюра.
    fn unmap2(&self, q: Pos2) -> (f64, f64) {
        (((q.x - self.o.x) / self.s) as f64, ((q.y - self.o.y) / self.s) as f64)
    }
    /// Обратное преобразование: точка экрана → пара координат в плоскости проекций.
    fn unmap(&self, pr: Proj, q: Pos2) -> (f64, f64) {
        let dx = ((q.x - self.o.x) / self.s) as f64;
        let dy = ((q.y - self.o.y) / self.s) as f64;
        match pr {
            Proj::H => (-dx, dy),  // (x, y)
            Proj::V => (-dx, -dy), // (x, z)
            Proj::W => (dx, -dy),  // (y, z)
        }
    }
}

fn dist_to_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

impl View2D {
    /// Запросить подгонку масштаба под сцену при следующей отрисовке.
    pub fn reset(&mut self) {
        self.needs_fit = true;
    }

    /// Габарит чертежа в координатах эпюра (от O, ось y вниз).
    fn extents(bx: &Aabb, p3: bool, extra: &[(f64, f64)]) -> (f64, f64, f64, f64) {
        let (lo, hi) = (bx.min, bx.max);
        // экранные смещения от O в единицах длины
        let mut x0 = -hi.x;
        let mut x1 = (-lo.x).max(if p3 { hi.y } else { 0.0 });
        let mut y0 = (-hi.z).min(lo.y);
        let mut y1 = (-lo.z).max(hi.y);
        for &(x, y) in extra {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        (x0, y0, x1, y1)
    }

    fn fit(&mut self, rect: Rect, bx: &Aabb, p3: bool, extra: &[(f64, f64)]) {
        let (x0, y0, x1, y1) = Self::extents(bx, p3, extra);
        self.fit_box(rect, (x0, y0, x1, y1), 0.92);
    }

    fn fit_box(&mut self, rect: Rect, (x0, y0, x1, y1): (f64, f64, f64, f64), fill: f32) {
        let w = (x1 - x0).max(1.0) as f32;
        let h = (y1 - y0).max(1.0) as f32;
        let s = (rect.width() * fill / w).min(rect.height() * fill / h).clamp(0.05, 60.0);
        self.scale = s;
        self.offset = -Vec2::new(((x0 + x1) * 0.5) as f32, ((y0 + y1) * 0.5) as f32) * s;
        self.needs_fit = false;
    }

    /// Рисует эпюр и обрабатывает ввод. Возвращает объект, по которому щёлкнули.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        scene: &mut Scene,
        geo: &HashMap<Id, Geo>,
        bx: &Aabb,
        st: &Settings,
        selected: &[Id],
        overlay: &Overlay,
    ) -> Out2D {
        let mut out = Out2D::default();
        if self.last_p3.is_some_and(|p| p != st.show_p3) {
            self.needs_fit = true;
        }
        self.last_p3 = Some(st.show_p3);
        if self.last_sheet.is_some_and(|p| p != st.sheet_mode) {
            self.needs_fit = true;
        }
        self.last_sheet = Some(st.sheet_mode);
        // новые проекции на дополнительных плоскостях и развёртки тоже должны войти в вид
        let mut extra = Vec::new();
        for g in geo.values() {
            match g {
                Geo::Aux(ag) => {
                    for g2 in geo.values() {
                        if let Some(p) = g2.as_point() {
                            extra.push(ag.frame.epure_of(p));
                        }
                    }
                }
                Geo::Sheet(sh) => extra.extend(sh.outline.iter().map(|x| x.0)),
                _ => {}
            }
        }
        if st.sheet_mode && scene.sheet.pos.is_none() {
            let (x0, y0, x1, y1) = Self::extents(bx, st.show_p3, &extra);
            scene.sheet.fit_scale((x0, y0), (x1, y1));
            scene.sheet.center_on((x0, y0), (x1, y1));
        }
        if self.needs_fit {
            if st.sheet_mode {
                let (pw, ph) = scene.sheet.format.size();
                let k = scene.sheet.k();
                let pos = scene.sheet.pos.unwrap_or((0.0, 0.0));
                self.fit_box(rect, (pos.0, pos.1, pos.0 + pw as f64 / k, pos.1 + ph as f64 / k), 0.96);
            } else {
                self.fit(rect, bx, st.show_p3, &extra);
            }
        }
        let resp = ui.interact(rect, ui.scope_id().with("view2d"), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, bg_color());

        let m = Mapper {
            o: rect.center() + self.offset,
            s: self.scale,
        };
        // лист: бумага, рамка, основная надпись
        let sheet = &scene.sheet;
        let k_sheet = sheet.k();
        let style = if st.sheet_mode {
            Style { sheet: true, mm: m.s / k_sheet as f32, color: st.sheet_color }
        } else {
            Style::screen()
        };
        // шаг штриховки: на листе 2,5 мм бумаги, на экране — 7 пикселей
        let hatch_step = if style.sheet { (2.5 * style.mm).max(2.0) } else { 7.0 };
        let sheet_pos = sheet.pos.unwrap_or((0.0, 0.0));
        let pap = |x: f32, y: f32| m.map2((sheet_pos.0 + x as f64 / k_sheet, sheet_pos.1 + y as f64 / k_sheet));
        let (paper_w, paper_h) = sheet.format.size();
        let mut sheet_texts: Vec<CapText> = Vec::new();
        if st.sheet_mode {
            painter.rect_filled(rect, 0.0, themed(gray(205), Color32::from_gray(70)));
            let pr = Rect::from_two_pos(pap(0.0, 0.0), pap(paper_w, paper_h));
            painter.rect_filled(pr.translate(Vec2::splat(3.0)), 0.0, Color32::from_black_alpha(60));
            painter.rect_filled(pr, 0.0, Color32::WHITE);
        }
        let projs: &[Proj] = if st.show_p3 {
            &[Proj::H, Proj::V, Proj::W]
        } else {
            &[Proj::H, Proj::V]
        };

        let hover = resp.hover_pos();
        let mut hits: Vec<Hit> = Vec::new();
        let mut shapes: Vec<Shape> = Vec::new();
        let mut top: Vec<Shape> = Vec::new(); // точки и подписи — поверх
        let font = FontId::proportional(14.0);
        // подписи проекций точек: совпавшие проекции подписываются вместе «A′ ≡ B′»
        let mut point_labels: Vec<(Pos2, String, Color32)> = Vec::new();
        // остальные подписи — размещаются в конце так, чтобы ничем не перекрываться
        let mut labels: Vec<Lbl> = Vec::new();
        // точки фигуры: по их проекциям считается длина осей
        let pts3 = figure_points(geo);

        // --- сетка
        if st.show_grid && !st.sheet_mode {
            let step = [1.0f32, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0]
                .into_iter()
                .find(|s| s * self.scale >= 18.0)
                .unwrap_or(500.0)
                * self.scale;
            let gc = gray(232);
            let mut x = m.o.x - ((m.o.x - rect.left()) / step).floor() * step;
            while x < rect.right() {
                shapes.push(Shape::line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0, gc),
                ));
                x += step;
            }
            let mut y = m.o.y - ((m.o.y - rect.top()) / step).floor() * step;
            while y < rect.bottom() {
                shapes.push(Shape::line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.0, gc),
                ));
                y += step;
            }
        }

        // линии сетки не мешают подписям
        let grid_n = shapes.len();
        if st.sheet_mode {
            let sd = crate::gost::sheet_draw(sheet);
            let ink = Color32::from_rgb(20, 20, 20);
            for (kind, [a, b]) in sd.lines {
                let w = if kind == Ln::Main { 1.6 } else { 0.8 };
                shapes.push(tagged(kind, vec![pap(a.0, a.1), pap(b.0, b.1)], Stroke::new(w, ink)));
            }
            for ((x, y), h, text) in sd.texts {
                sheet_texts.push(CapText { pos: pap(x, y), h: h * style.mm, text, color: ink, angle: 0.0 });
            }
        }

        // --- оси: длина — габарит проекций фигуры плюс 10 % с каждой стороны
        let ax = Stroke::new(1.3, axis_color());
        let mut scr: Vec<Pos2> = Vec::new();
        for p in &pts3 {
            for pr in projs {
                scr.push(m.map(*pr, *p));
            }
        }
        let span = |v: &mut dyn Iterator<Item = f32>| -> Option<(f32, f32)> {
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for x in v {
                lo = lo.min(x);
                hi = hi.max(x);
            }
            (lo <= hi).then_some((lo, hi))
        };
        let (xl, xr) = span(&mut scr.iter().map(|q| q.x).chain([m.o.x])).unwrap_or((m.o.x - 100.0, m.o.x));
        let (yt, yb) = span(&mut scr.iter().map(|q| q.y).chain([m.o.y])).unwrap_or((m.o.y - 100.0, m.o.y + 100.0));
        let pad_x = ((xr - xl) * 0.1).max(12.0);
        let pad_y = ((yb - yt) * 0.1).max(12.0);
        // пока нет точек вне осей — оси бесконечные (на всё поле)
        let infinite = !pts3.iter().any(|p| off_axes(*p));
        let (x_left, x_right, y_top, y_bot) = if infinite {
            (rect.left() + 4.0, rect.right() - 4.0, rect.top() + 4.0, rect.bottom() - 4.0)
        } else {
            let x_right = if st.show_p3 || xr > m.o.x + 0.5 { xr + pad_x } else { m.o.x };
            (xl - pad_x, x_right, yt - pad_y, yb + pad_y)
        };
        shapes.push(tagged(Ln::Thin, vec![Pos2::new(x_left, m.o.y), Pos2::new(x_right, m.o.y)], ax));
        shapes.push(tagged(Ln::Thin, vec![Pos2::new(m.o.x, y_top), Pos2::new(m.o.x, y_bot)], ax));
        // нарисованные оси — для подсветки оси перехода той же длины
        let mut axis_segs: Vec<(Pos2, Pos2)> = vec![
            (Pos2::new(x_left, m.o.y), Pos2::new(x_right, m.o.y)),
            (Pos2::new(m.o.x, y_top), Pos2::new(m.o.x, y_bot)),
        ];
        let afont = FontId::proportional(16.0);
        let axis_labels: Vec<(Pos2, Vec2, &str)> = {
            // у бесконечных осей подписи — с отступом от края поля, чтобы не обрезались
            let inset = if infinite { 26.0 } else { 0.0 };
            let mut v = vec![
                (Pos2::new(x_left + inset * 0.5, m.o.y), Vec2::new(0.0, -1.0), "X"),
                (Pos2::new(m.o.x, y_top + inset), Vec2::new(1.0, 0.0), "Z"),
                (Pos2::new(m.o.x, y_bot - inset), Vec2::new(1.0, 0.0), "Y"),
                (m.o, Vec2::new(1.0, 1.0), "O"),
            ];
            if st.show_p3 && !infinite {
                v.push((Pos2::new(x_right, m.o.y), Vec2::new(0.0, 1.0), "Y"));
            }
            v
        };
        if st.show_p3 {
            // постоянная прямая эпюра (биссектриса)
            let len = (x_right - m.o.x).max(y_bot - m.o.y).max(0.0);
            shapes.push(Shape::line_segment(
                [m.o, m.o + Vec2::new(len, len)],
                Stroke::new(1.0, gray(150)),
            ));
        }
        // подписи полей
        let field_font = FontId::proportional(13.0);
        let fc = gray(160);
        let field_labels = [
            (m.o + Vec2::new(-14.0, -12.0), Vec2::new(-1.0, -1.0), "π₂"),
            (m.o + Vec2::new(-14.0, 12.0), Vec2::new(-1.0, 1.0), "π₁"),
        ];

        // --- видимость: непрозрачные фигуры плоскостей и поверхности
        let opaque = if st.show_visibility {
            crate::visibility::opaque_triangles(geo, &|id| scene.get(id).is_some_and(|o| o.visible))
        } else {
            vec![]
        };
        let mk_occ = |f: crate::scene::Frame| (!opaque.is_empty()).then(|| Occluders::new(f, &opaque));
        let occ_main: Vec<Option<Occluders>> =
            projs.iter().map(|pr| mk_occ(crate::scene::Frame::main(*pr))).collect();

        // --- объекты
        let link = Stroke::new(0.8, link_color());
        for o in scene.objects.iter().filter(|o| o.visible) {
            let Some(g) = geo.get(&o.id) else { continue };
            let sel = selected.contains(&o.id);
            let col = color(o.color);
            let width = if sel { 2.8 } else { 1.6 };
            let stroke = Stroke::new(width, col);
            match g {
                Geo::Point(p) => {
                    let p = *p;
                    let ph = m.map(Proj::H, p);
                    let pv = m.map(Proj::V, p);
                    let pw = m.map(Proj::W, p);
                    if st.show_links {
                        shapes.push(tagged(Ln::Link, vec![ph, pv], link));
                        if st.show_p3 {
                            shapes.push(tagged(Ln::Link, vec![pv, pw], link));
                            // через постоянную прямую: (x,y) → (y,y) → (y,z)
                            let k = m.o + Vec2::new(pw.x - m.o.x, pw.x - m.o.x);
                            shapes.push(tagged(Ln::Link, vec![ph, k, pw], link));
                        }
                    }
                    let free = matches!(o.def, Def::Point { .. });
                    for (i, pr) in projs.iter().enumerate() {
                        let q = m.map(*pr, p);
                        if sel {
                            top.push(Shape::circle_filled(q, 7.0, with_alpha(SELECT_COLOR, 120)));
                        }
                        top.push(Shape::circle_filled(q, 3.8, col));
                        if !free {
                            top.push(Shape::circle_stroke(q, 5.5, Stroke::new(1.0, col)));
                        }
                        // точку на поверхности можно двигать в поле, где задана её проекция
                        // перемещённую точку (плоскопараллельное перемещение) — в поле плоскости перемещения
                        let movable = free
                            || matches!(o.def, Def::PointSurf { proj, .. } if proj == *pr)
                            || matches!(o.def, Def::PointMove { plane: crate::scene::RotPlane::Main(mp), .. } if mp == *pr);
                        hits.push(Hit::Point(q, o.id, *pr, movable));
                        if st.show_labels {
                            point_labels.push((q, sub(&o.name, i as u8 + 1), col));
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
                    for (i, pr) in projs.iter().enumerate() {
                        let (qa, qb) = (m.map(*pr, a), m.map(*pr, b));
                        if sel {
                            shapes.push(Shape::line_segment(
                                [qa, qb],
                                Stroke::new(7.0, with_alpha(SELECT_COLOR, 110)),
                            ));
                        }
                        if (qa - qb).length() < 0.8 {
                            // проецирующая прямая вырождается в точку
                            top.push(Shape::circle_stroke(qa, 4.5, stroke));
                        } else {
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &[a, b], &|p| m.map(*pr, p), stroke);
                        }
                        hits.push(Hit::Seg(qa, qb, o.id, *pr));
                        let is_seg = matches!(g, Geo::Segment(..));
                        // вырожденный отрезок подписан совпавшими проекциями концов (A ≡ B)
                        if st.show_labels && !(is_seg && (qa - qb).length() < 0.8) {
                            // отрезок — у середины (у концов подписи точек), прямая — у конца
                            let at = if is_seg { qa + (qb - qa) * 0.5 } else { qb + (qb - qa).normalized() * -24.0 };
                            labels.push(Lbl::along(at, qb - qa, sub(&o.name, i as u8 + 1), font.clone(), col));
                        }
                    }
                }
                Geo::Plane(pl, pts) => {
                    // проекции определяющего треугольника
                    if pts.len() >= 3 {
                        let mut loop3 = pts.clone();
                        loop3.push(pts[0]);
                        for (i, pr) in projs.iter().enumerate() {
                            let poly: Vec<Pos2> = pts.iter().map(|p| m.map(*pr, *p)).collect();
                            let alpha = if sel { 70 } else { 35 };
                            shapes.push(Shape::convex_polygon(
                                poly.clone(),
                                with_alpha(col, alpha),
                                Stroke::NONE,
                            ));
                            let edge = Stroke::new(1.2, gray(70));
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &loop3, &|p| m.map(*pr, p), edge);
                            for k in 0..poly.len() {
                                hits.push(Hit::Seg(poly[k], poly[(k + 1) % poly.len()], o.id, *pr));
                            }
                        }
                    }
                    // у плоскости, заданной следами, следы видны всегда
                    if st.show_traces || matches!(o.def, Def::PlaneTraces { .. }) {
                        let traces = [
                            (Proj::H, V3::Z, "h"),
                            (Proj::V, V3::Y, "f"),
                            (Proj::W, V3::X, "p"),
                        ];
                        for (pr, n, letter) in traces {
                            if pr == Proj::W && !st.show_p3 {
                                continue;
                            }
                            let Some(t) = intersect_planes(*pl, Plane3 { n, d: 0.0 }) else {
                                continue;
                            };
                            // плоскость, заданная следами: h₀ и f₀ — лучи из точки схода X
                            let ray = match (o.def.clone(), pr) {
                                (Def::PlaneTraces { x, ah, af }, Proj::H | Proj::V) => {
                                    let a = if pr == Proj::H { ah } else { af }.to_radians();
                                    let d = if pr == Proj::H { V3::new(a.cos(), a.sin(), 0.0) } else { V3::new(a.cos(), 0.0, a.sin()) };
                                    let len = ((bx.max - bx.min).len() * 0.45).max(60.0);
                                    Some((V3::new(x, 0.0, 0.0), V3::new(x, 0.0, 0.0) + d * len))
                                }
                                _ => None,
                            };
                            let Some((a, b)) = ray.or_else(|| bx.clip_line(t)) else { continue };
                            let (qa, qb) = (m.map(pr, a), m.map(pr, b));
                            if sel {
                                shapes.push(Shape::line_segment(
                                    [qa, qb],
                                    Stroke::new(7.0, with_alpha(SELECT_COLOR, 110)),
                                ));
                            }
                            shapes.push(Shape::line_segment([qa, qb], Stroke::new(width, col)));
                            hits.push(Hit::Seg(qa, qb, o.id, pr));
                            if st.show_labels {
                                // подпись у конца, дальнего от оси
                                let far = if (qa - m.o).length() > (qb - m.o).length() {
                                    (qa, qb)
                                } else {
                                    (qb, qa)
                                };
                                let at = far.0 + (far.1 - far.0).normalized() * 24.0;
                                labels.push(Lbl::along(at, far.1 - far.0, format!("{letter}₀{}", o.name), font.clone(), col));
                            }
                        }
                        // точка схода следов X на оси x
                        if let Def::PlaneTraces { x, .. } = o.def {
                            let q = m.map(Proj::H, V3::new(x, 0.0, 0.0));
                            top.push(Shape::circle_filled(q, 3.0, col));
                            if st.show_labels {
                                point_labels.push((q, format!("X{}", o.name), col));
                            }
                        }
                    }
                }
                Geo::Curve(..) | Geo::Curves(..) => {
                    let parts = g.parts().unwrap_or_default();
                    for (i, pr) in projs.iter().enumerate() {
                        for (k, &(pts, closed)) in parts.iter().enumerate() {
                            let mut p3 = pts.to_vec();
                            if closed && !p3.is_empty() {
                                p3.push(p3[0]);
                            }
                            let q: Vec<Pos2> = p3.iter().map(|p| m.map(*pr, *p)).collect();
                            if sel {
                                shapes.push(Shape::line(q.clone(), Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
                            }
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &p3, &|p| m.map(*pr, p), stroke);
                            for w in q.windows(2) {
                                hits.push(Hit::Seg(w[0], w[1], o.id, *pr));
                            }
                            if k == 0 && st.show_labels && q.len() > 4 {
                                let j = q.len() / 5;
                                labels.push(Lbl::along(q[j], q[j + 1] - q[j], sub(&o.name, i as u8 + 1), font.clone(), col));
                            }
                        }
                        // фигура сечения — штриховка (замкнутые части, все вместе: чёт-нечет)
                        if st.hatch && matches!(o.def, Def::SurfSection { .. }) {
                            let edges: Vec<(Pos2, Pos2)> = parts
                                .iter()
                                .filter(|(p, closed)| *closed && p.len() > 2)
                                .flat_map(|(p, _)| {
                                    let q: Vec<Pos2> = p.iter().map(|x| m.map(*pr, *x)).collect();
                                    (0..q.len()).map(move |j| (q[j], q[(j + 1) % q.len()]))
                                })
                                .collect();
                            for (a, b) in hatch(&edges, hatch_step, m.o) {
                                shapes.push(tagged(Ln::Thin, vec![a, b], Stroke::new(0.8, col)));
                            }
                        }
                    }
                }
                Geo::Surface(sg) => {
                    let normals = sg.normals();
                    for (i, pr) in projs.iter().enumerate() {
                        let view = match pr {
                            Proj::H => V3::Z,
                            Proj::V => V3::Y,
                            Proj::W => V3::X,
                        };
                        let mut label_at: Option<Pos2> = None;
                        if st.show_generators {
                            for (a, b) in sg.generators(16) {
                                let gs = Stroke::new(0.8, with_alpha(col, 110));
                                vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &[a, b], &|p| m.map(*pr, p), gs);
                            }
                        }
                        // очерк
                        let sil = sg.silhouette(view, &normals);
                        for line in crate::visibility::chain(&sil) {
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &line, &|p| m.map(*pr, p), stroke);
                        }
                        for (a, b) in sil {
                            let (qa, qb) = (m.map(*pr, a), m.map(*pr, b));
                            if sel {
                                shapes.push(Shape::line_segment(
                                    [qa, qb],
                                    Stroke::new(6.0, with_alpha(SELECT_COLOR, 100)),
                                ));
                            }
                            hits.push(Hit::Seg(qa, qb, o.id, *pr));
                            if label_at.is_none_or(|l| qa.y < l.y) {
                                label_at = Some(qa);
                            }
                        }
                        // ограничивающие линии
                        for line in sg.boundaries() {
                            let q: Vec<Pos2> = line.iter().map(|p| m.map(*pr, *p)).collect();
                            if sel {
                                shapes.push(Shape::line(q.clone(), Stroke::new(6.0, with_alpha(SELECT_COLOR, 100))));
                            }
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &line, &|p| m.map(*pr, p), stroke);
                            for w in q.windows(2) {
                                hits.push(Hit::Seg(w[0], w[1], o.id, *pr));
                            }
                            if label_at.is_none() {
                                label_at = q.first().copied();
                            }
                        }
                        if st.show_labels
                            && let Some(at) = label_at
                        {
                            labels.push(Lbl::at(at, Vec2::new(1.0, -1.0), sub(&o.name, i as u8 + 1), FontId::proportional(15.0), col));
                        }
                    }
                }
                Geo::Poly(pg) => {
                    let edges = pg.edges();
                    let n = pg.bot.len();
                    for (i, pr) in projs.iter().enumerate() {
                        for (a, b) in &edges {
                            let (qa, qb) = (m.map(*pr, *a), m.map(*pr, *b));
                            if sel {
                                shapes.push(Shape::line_segment([qa, qb], Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
                            }
                            vis_line(&mut shapes, occ_main[i].as_ref(), o.id, &[*a, *b], &|p| m.map(*pr, p), stroke);
                            hits.push(Hit::Seg(qa, qb, o.id, *pr));
                        }
                        // вычисленные вершины верхнего основания призмы: B₁, C₁…
                        if let Def::Prism { base, .. } = &o.def {
                            for (k, bid) in base.iter().enumerate().take(n).skip(1) {
                                let q = m.map(*pr, pg.verts[n + k]);
                                top.push(Shape::circle_filled(q, 2.8, col));
                                if st.show_labels {
                                    let nm = scene.get(*bid).map(|x| x.name.clone()).unwrap_or_default();
                                    point_labels.push((q, sub(&format!("{nm}₁"), i as u8 + 1), col));
                                }
                            }
                        }
                        if st.show_labels && !edges.is_empty() {
                            let c = pg.verts.iter().fold(V3::ZERO, |s, p| s + *p) / pg.verts.len() as f64;
                            labels.push(Lbl::at(m.map(*pr, c), Vec2::ZERO, sub(&o.name, i as u8 + 1), FontId::proportional(15.0), col));
                        }
                    }
                }
                Geo::Sheet(sh) => {
                    let Def::Unfold { solid, .. } = o.def else { continue };
                    let main = Stroke::new(if sel { 2.6 } else { 1.6 }, col);
                    let fold = Stroke::new(0.9, col);
                    for (a, b) in &sh.outline {
                        let (qa, qb) = (m.map2(*a), m.map2(*b));
                        if sel {
                            shapes.push(Shape::line_segment([qa, qb], Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
                        }
                        shapes.push(Shape::line_segment([qa, qb], main));
                        hits.push(Hit::Seg(qa, qb, o.id, Proj::H));
                    }
                    // линии сгиба — штрихпунктирные с двумя точками (ГОСТ 2.303)
                    for (a, b) in &sh.folds {
                        let (qa, qb) = (m.map2(*a), m.map2(*b));
                        shapes.push(tagged(Ln::Fold, vec![qa, qb], fold));
                        hits.push(Hit::Seg(qa, qb, o.id, Proj::H));
                    }
                    let pts: Vec<Pos2> = sh.outline.iter().map(|x| m.map2(x.0)).collect();
                    let c = if pts.is_empty() {
                        m.o
                    } else {
                        (pts.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / pts.len() as f32).to_pos2()
                    };
                    if st.show_labels {
                        for (p, t) in &sh.labels {
                            let q = m.map2(*p);
                            labels.push(Lbl::at(q, (q - c).normalized(), t.clone(), font.clone(), col));
                        }
                        if let Some(lo) = pts.iter().copied().reduce(|a, b| if b.y > a.y { b } else { a }) {
                            labels.push(Lbl::at(lo, Vec2::new(0.0, 1.0), format!("развёртка {}", o.name), font.clone(), col));
                        }
                    }
                    // перенос на развёртку линий и точек тела
                    for other in scene.objects.iter().filter(|x| x.visible) {
                        let on = match other.def {
                            Def::SurfSection { surf, .. } | Def::PointLS { surf, .. } | Def::PointSurf { surf, .. } => surf == solid,
                            Def::SurfInter { a, b, .. } => a == solid || b == solid,
                            _ => false,
                        };
                        if !on {
                            continue;
                        }
                        let oc = color(other.color);
                        match geo.get(&other.id) {
                            Some(g2 @ (Geo::Curve(..) | Geo::Curves(..))) => {
                                for (p3, closed) in g2.parts().unwrap_or_default() {
                                    for line in sh.map_polyline(p3, closed) {
                                        let q: Vec<Pos2> = line.iter().map(|p| m.map2(*p)).collect();
                                        shapes.push(Shape::line(q, Stroke::new(1.8, oc)));
                                    }
                                }
                            }
                            Some(Geo::Point(p)) => {
                                if let Some((q, d)) = sh.map_point(*p)
                                    && d < 1e-3 * (1.0 + p.len())
                                {
                                    let q = m.map2(q);
                                    top.push(Shape::circle_filled(q, 3.0, oc));
                                    if st.show_labels {
                                        point_labels.push((q, format!("{}⁰", other.name), oc));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Geo::Flat(segs, dashed) => {
                    let st2 = Stroke::new(if sel { 2.4 } else { 1.2 }, col);
                    for (a, b) in segs {
                        let (qa, qb) = (m.map2(*a), m.map2(*b));
                        if sel {
                            shapes.push(Shape::line_segment([qa, qb], Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
                        }
                        if *dashed {
                            shapes.push(tagged(Ln::Hidden, vec![qa, qb], Stroke::new(st2.width * 0.6, st2.color)));
                        } else {
                            shapes.push(Shape::line_segment([qa, qb], st2));
                        }
                        hits.push(Hit::Seg(qa, qb, o.id, Proj::H));
                    }
                    // натуральная величина сечения — штриховка
                    if st.hatch && matches!(o.def, Def::SectionTrue { .. }) {
                        let edges: Vec<(Pos2, Pos2)> = segs.iter().map(|(a, b)| (m.map2(*a), m.map2(*b))).collect();
                        for (a, b) in hatch(&edges, hatch_step, m.o) {
                            shapes.push(tagged(Ln::Thin, vec![a, b], Stroke::new(0.8, col)));
                        }
                    }
                    // натуральная величина сечения: подпись у верхней точки
                    if matches!(o.def, Def::SectionTrue { .. })
                        && st.show_labels
                        && let Some(top_pt) = segs.iter().map(|x| m.map2(x.0)).min_by(|a, b| a.y.total_cmp(&b.y))
                    {
                        labels.push(Lbl::at(top_pt, Vec2::new(0.0, -1.0), o.name.clone(), font.clone(), col));
                    }
                    // метод прямоугольного треугольника: подписи катета, гипотенузы и угла
                    if let Def::TrueLen { seg, field, flip } = o.def
                        && let (Some(Geo::Segment(a, b)), Some(f)) = (geo.get(&seg), field.frame(geo))
                    {
                        let t = crate::scene::true_len_tri(&f, *a, *b, flip);
                        let (qa, qb, qt) = (m.map2(t.a), m.map2(t.b), m.map2(t.t));
                        let (dn, an) = match field {
                            crate::scene::RotPlane::Main(Proj::H) => ("Δz", "α"),
                            crate::scene::RotPlane::Main(Proj::V) => ("Δy", "β"),
                            crate::scene::RotPlane::Main(Proj::W) => ("Δx", "γ"),
                            crate::scene::RotPlane::Aux(_) => ("Δ", "φ"),
                        };
                        // прямой угол в B
                        if (qt - qb).length() > 8.0 && (qa - qb).length() > 8.0 {
                            let u = (qa - qb).normalized() * 6.0;
                            let w = (qt - qb).normalized() * 6.0;
                            shapes.push(Shape::line(vec![qb + u, qb + u + w, qb + w], Stroke::new(0.9, col)));
                        }
                        // дуга угла наклона в A
                        if (qt - qa).length() > 20.0 && (qb - qa).length() > 20.0 && t.angle > 0.5 {
                            let (a0, a1) = ((qb - qa).angle(), (qt - qa).angle());
                            let mut d = a1 - a0;
                            while d > std::f32::consts::PI {
                                d -= std::f32::consts::TAU;
                            }
                            while d < -std::f32::consts::PI {
                                d += std::f32::consts::TAU;
                            }
                            let arc: Vec<Pos2> =
                                (0..=12).map(|k| qa + Vec2::angled(a0 + d * k as f32 / 12.0) * 18.0).collect();
                            shapes.push(Shape::line(arc, Stroke::new(1.0, col)));
                            if st.show_labels {
                                let mid = qa + Vec2::angled(a0 + d * 0.5) * 30.0;
                                labels.push(Lbl::at(mid, Vec2::ZERO, format!("{an} = {}°", fmt(t.angle)), font.clone(), col));
                            }
                        }
                        if st.show_labels {
                            labels.push(Lbl::along(
                                qa + (qt - qa) * 0.5,
                                qt - qa,
                                format!("|{}| = {}", scene.get(seg).map(|x| x.name.as_str()).unwrap_or("?"), fmt(t.len)),
                                font.clone(),
                                col,
                            ));
                            if (qt - qb).length() > 12.0 {
                                labels.push(Lbl::along(qb + (qt - qb) * 0.5, qt - qb, dn.to_string(), font.clone(), col));
                            }
                        }
                    }
                }
                Geo::Aux(_) | Geo::Invalid(_) => {}
            }
        }

        // --- дополнительные плоскости проекций: новая ось и новые проекции
        for o in scene.objects.iter().filter(|o| o.visible) {
            let Some(Geo::Aux(ag)) = geo.get(&o.id) else { continue };
            let n = scene.aux_index(o.id);
            let f = ag.frame;
            // базовая плоскость: номер и название
            let (bi, bname) = match ag.parent {
                Some(pid) => (scene.aux_index(pid), scene.get(pid).map(|x| x.name.clone()).unwrap_or_default()),
                None => (ag.base.index(), ag.base.name().to_string()),
            };
            let sel = selected.contains(&o.id);
            let col = color(o.color);
            // новая ось x₁₄ (x₄₅…): габарит проекций фигуры на базовой и новой плоскости + 10 %
            let a = m.map2(f.o2);
            let b = m.map2((f.o2.0 + f.du.0, f.o2.1 + f.du.1));
            let dir = (b - a).normalized();
            let ts = pts3
                .iter()
                .flat_map(|p| [m.map2(f.epure_of(*p)), m.map2(ag.base_frame.epure_of(*p))])
                .map(|q| (q - a).dot(dir));
            let (t0, t1) = span(&mut ts.into_iter()).unwrap_or((-100.0, 100.0));
            let pad = ((t1 - t0) * 0.1).max(12.0).max((80.0 - (t1 - t0)) / 2.0);
            let (qa, qb) = (a + dir * (t0 - pad), a + dir * (t1 + pad));
            if sel {
                shapes.push(Shape::line_segment([qa, qb], Stroke::new(7.0, with_alpha(SELECT_COLOR, 110))));
            }
            shapes.push(tagged(Ln::Thin, vec![qa, qb], Stroke::new(1.3, axis_color())));
            axis_segs.push((qa, qb));
            if let Some((ca, cb)) = clip_to_rect(qa, qb, rect) {
                hits.push(Hit::Seg(ca, cb, o.id, ag.base));
            }
            // подписи: x₁₄ — у конца оси, дальнего от начала координат; названия плоскостей — по сторонам
            let (end, other_end) = if (qb - m.o).length() > (qa - m.o).length() { (qb, qa) } else { (qa, qb) };
            let along = (end - other_end).normalized();
            let tip = m.map2((f.o2.0 + f.dv.0, f.o2.1 + f.dv.1));
            let new_side = (tip - a).normalized();
            let mut t = format!("x{}{}", subscript(bi), subscript(n));
            if let Def::AuxProj { align: Some(al), .. } = &o.def {
                t += &format!(" {} {}", if al.perp { "⊥" } else { "∥" }, crate::scene::align_name(scene, al, Some(bi)));
            }
            labels.push(Lbl::at(end, -new_side, t, FontId::proportional(15.0), axis_color()));
            labels.push(Lbl::at(end - along * 24.0, new_side, o.name.clone(), field_font.clone(), col));
            labels.push(Lbl::at(end - along * 24.0, -new_side + along * 0.0, bname, field_font.clone(), fc));
            let pnt = |v: V3| m.map2(f.epure_of(v));
            let occ = mk_occ(f);
            let occ = occ.as_ref();
            // проекции объектов на новую плоскость
            for other in scene.objects.iter().filter(|x| x.visible && x.id != o.id) {
                let Some(g2) = geo.get(&other.id) else { continue };
                let oc = color(other.color);
                let st2 = Stroke::new(1.6, oc);
                match g2 {
                    Geo::Point(p) => {
                        let q = pnt(*p);
                        if st.show_links {
                            let qb = m.map2(ag.base_frame.epure_of(*p));
                            shapes.push(tagged(Ln::Link, vec![qb, q], link));
                        }
                        top.push(Shape::circle_filled(q, 3.4, oc));
                        if st.show_labels {
                            point_labels.push((q, sub(&other.name, n), oc));
                        }
                    }
                    Geo::Segment(..) | Geo::Line(_) => {
                        let ends = match g2 {
                            Geo::Segment(a, b) => Some((*a, *b)),
                            Geo::Line(l) => bx.clip_line(*l),
                            _ => None,
                        };
                        let Some((a, b)) = ends else { continue };
                        let (qa, qb) = (pnt(a), pnt(b));
                        if (qa - qb).length() < 0.8 {
                            top.push(Shape::circle_stroke(qa, 4.5, st2));
                        } else {
                            vis_line(&mut shapes, occ, other.id, &[a, b], &pnt, st2);
                        }
                        let is_seg = matches!(g2, Geo::Segment(..));
                        // вырожденный отрезок подписан совпавшими проекциями концов (A ≡ B)
                        if st.show_labels && !(is_seg && (qa - qb).length() < 0.8) {
                            // отрезок — у середины (у концов подписи точек), прямая — у конца
                            let at = if is_seg { qa + (qb - qa) * 0.5 } else { qb + (qb - qa).normalized() * -24.0 };
                            labels.push(Lbl::along(at, qb - qa, sub(&other.name, n), font.clone(), oc));
                        }
                    }
                    Geo::Plane(_, pts) if pts.len() >= 3 => {
                        let poly: Vec<Pos2> = pts.iter().map(|p| pnt(*p)).collect();
                        shapes.push(Shape::convex_polygon(poly, with_alpha(oc, 30), Stroke::NONE));
                        let mut loop3 = pts.clone();
                        loop3.push(pts[0]);
                        vis_line(&mut shapes, occ, other.id, &loop3, &pnt, Stroke::new(1.2, gray(70)));
                    }
                    Geo::Poly(pg) => {
                        for (a, b) in pg.edges() {
                            vis_line(&mut shapes, occ, other.id, &[a, b], &pnt, st2);
                        }
                    }
                    Geo::Curve(..) | Geo::Curves(..) => {
                        for (pts, closed) in g2.parts().unwrap_or_default() {
                            let mut p3 = pts.to_vec();
                            if closed && !p3.is_empty() {
                                p3.push(p3[0]);
                            }
                            vis_line(&mut shapes, occ, other.id, &p3, &pnt, st2);
                        }
                    }
                    Geo::Surface(sg) => {
                        let normals = sg.normals();
                        for line in crate::visibility::chain(&sg.silhouette(ag.plane.n, &normals)) {
                            vis_line(&mut shapes, occ, other.id, &line, &pnt, st2);
                        }
                        for line in sg.boundaries() {
                            vis_line(&mut shapes, occ, other.id, &line, &pnt, st2);
                        }
                    }
                    _ => {}
                }
            }
        }

        // конкурирующие точки двух выбранных прямых: в поле, где проекции пересекаются,
        // а сами прямые — нет, точки 1 ≡ 2 совпадают; видна та, что ближе к наблюдателю
        if st.show_competing && selected.len() == 2 {
            let ends = |id: Id| match geo.get(&id) {
                Some(Geo::Segment(a, b)) => Some((*a, *b)),
                Some(Geo::Line(l)) => bx.clip_line(*l),
                _ => None,
            };
            if let (Some(l1), Some(l2)) = (ends(selected[0]), ends(selected[1])) {
                let acc = Color32::from_rgb(214, 120, 30);
                let ls = Stroke::new(0.9, acc);
                let size = (bx.max - bx.min).len().max(1.0);
                let mut k = 1;
                for pr in projs {
                    let f = crate::scene::Frame::main(*pr);
                    let Some((p1, p2)) = competing(&f, l1, l2) else { continue };
                    let depth = |p: V3| p.dot(f.n);
                    if (depth(p1) - depth(p2)).abs() < 1e-6 * size {
                        continue; // прямые пересекаются
                    }
                    // ближняя к наблюдателю — первая
                    let (front, back) = if depth(p1) > depth(p2) { (p1, p2) } else { (p2, p1) };
                    let partner = if *pr == Proj::V { Proj::H } else { Proj::V };
                    let (i, j) = (pr.index(), partner.index());
                    let q = m.map(*pr, front);
                    let (qf, qb) = (m.map(partner, front), m.map(partner, back));
                    let far = if (qf - q).length() > (qb - q).length() { qf } else { qb };
                    shapes.push(tagged(Ln::Construct, vec![q, far], ls));
                    let name = format!("{}≡{}", sub(&k.to_string(), i), sub(&(k + 1).to_string(), i));
                    top.push(Shape::circle_stroke(q, 4.0, Stroke::new(1.4, acc)));
                    labels.push(Lbl::at(q, Vec2::new(1.0, -1.0), name, font.clone(), acc));
                    for (pt, n) in [(qf, k), (qb, k + 1)] {
                        top.push(Shape::circle_filled(pt, 3.0, acc));
                        labels.push(Lbl::at(pt, Vec2::new(1.0, 0.0), sub(&n.to_string(), j), font.clone(), acc));
                    }
                    k += 2;
                }
            }
        }

        // позиционные задачи с поверхностями: решение через вспомогательные плоскости
        // (для выбранных объектов)
        {
            use crate::sections::slice;
            let acc = Color32::from_rgb(214, 120, 30);
            let aux_st = Stroke::new(1.4, acc);
            let tris = |id: Id| geo.get(&id).and_then(crate::sections::solid_tris);
            // ломаные во всех полях тонким штрихом
            let draw_parts = |shapes: &mut Vec<Shape>, parts: &crate::sections::Polylines, stroke: Stroke| {
                for pr in projs {
                    for (pts, closed) in parts {
                        let mut q: Vec<Pos2> = pts.iter().map(|p| m.map(*pr, *p)).collect();
                        if *closed && !q.is_empty() {
                            q.push(q[0]);
                        }
                        shapes.push(tagged(Ln::Construct, q, stroke));
                    }
                }
            };
            // след горизонтальной плоскости уровня z = h на π₂ и π₃ по габариту ломаных
            let level_trace = |shapes: &mut Vec<Shape>, labels: &mut Vec<Lbl>, parts: &[&crate::sections::Polylines], h: f64, name: &str| {
                let pts: Vec<V3> = parts.iter().flat_map(|p| p.iter().flat_map(|x| x.0.iter().copied())).collect();
                let Some(lo) = pts.iter().copied().reduce(|a, b| a.min(b)) else { return };
                let hi = pts.iter().copied().reduce(|a, b| a.max(b)).unwrap_or(lo);
                let pad = 8.0;
                for (pr, a, b) in [
                    (Proj::V, V3::new(lo.x - pad, 0.0, h), V3::new(hi.x + pad, 0.0, h)),
                    (Proj::W, V3::new(0.0, lo.y - pad, h), V3::new(0.0, hi.y + pad, h)),
                ] {
                    if pr == Proj::W && !st.show_p3 {
                        continue;
                    }
                    let (qa, qb) = (m.map(pr, a), m.map(pr, b));
                    shapes.push(Shape::line_segment([qa, qb], aux_st));
                    if st.show_labels && !name.is_empty() {
                        let end = if qa.x < qb.x { qa } else { qb };
                        labels.push(Lbl::at(end, Vec2::new(-1.0, 0.0), format!("f₀{name}"), font.clone(), acc));
                    }
                }
            };
            let obj_color = |id: Id| color(scene.get(id).map(|x| x.color).unwrap_or([0; 3]));
            // способ посредников: посредники, их сечения обеих поверхностей, общие точки;
            // `upto` — сколько шагов показать (0 — все), последний показанный выделяется
            let draw_build = |shapes: &mut Vec<Shape>,
                              top: &mut Vec<Shape>,
                              labels: &mut Vec<Lbl>,
                              bd: &crate::mediators::Build,
                              ca: Color32,
                              cb: Color32,
                              upto: usize| {
                use crate::mediators::Med;
                let cnt = if upto == 0 { bd.steps.len() } else { upto.min(bd.steps.len()) };
                // построение шага — только в своём поле (сферы — где плоскость осей ему параллельна)
                let in_field = |f: Option<V3>, pr: Proj| f.is_none_or(|n| crate::scene::Frame::main(pr).n.cross(n).len() < 1e-6);
                let seg = |shapes: &mut Vec<Shape>, pr: Proj, (p, q): (V3, V3), st: Stroke| {
                    shapes.push(tagged(Ln::Construct, vec![m.map(pr, p), m.map(pr, q)], st));
                };
                let thin = Stroke::new(0.9, with_alpha(acc, 200));
                for pr in projs {
                    for sg in &bd.aux {
                        seg(shapes, *pr, *sg, thin);
                    }
                    for (p, name) in &bd.marks {
                        let q = m.map(*pr, *p);
                        top.push(Shape::circle_filled(q, 2.6, acc));
                        if st.show_labels {
                            labels.push(Lbl::at(q, Vec2::new(1.0, 1.0), sub(name, pr.index()), font.clone(), acc));
                        }
                    }
                }
                // теорема Монжа: общая вписанная сфера, плоские кривые — отрезками
                if let Some(mg) = &bd.monge {
                    for pr in projs.iter().filter(|pr| in_field(Some(mg.field), **pr)) {
                        let f = crate::scene::Frame::main(*pr);
                        let mut q: Vec<Pos2> = crate::surfaces::circle(mg.c, f.n, mg.r, 96).iter().map(|p| m.map(*pr, *p)).collect();
                        q.push(q[0]);
                        shapes.extend(Shape::dashed_line(&q, Stroke::new(1.0, acc), 5.0, 3.0));
                        for sg in &mg.segs {
                            seg(shapes, *pr, *sg, Stroke::new(2.2, with_alpha(acc, 230)));
                        }
                    }
                }
                let mut num = 1;
                for (k, s) in bd.steps.iter().take(cnt).enumerate() {
                    let cur = upto != 0 && k + 1 == cnt;
                    // по шагам: от прежних посредников остаются только найденные точки
                    let full = upto == 0 || cur;
                    let outline = matches!(s.med, Med::Outline(_));
                    let w = if cur || outline { 1.6 } else { 0.8 };
                    let mst = Stroke::new(if cur { 1.6 } else { 1.0 }, with_alpha(acc, if cur { 255 } else { 190 }));
                    if full {
                        // сфера-посредник своей окружностью — во всех полях; остальное — в своём
                        let plane = matches!(s.med, Med::Plane(_)) && s.field.is_none();
                        for pr in projs.iter().filter(|pr| plane || in_field(s.field, **pr)) {
                            for (parts, col) in [(&s.sec_a, ca), (&s.sec_b, cb)] {
                                for (pts, closed) in parts {
                                    let mut q: Vec<Pos2> = pts.iter().map(|p| m.map(*pr, *p)).collect();
                                    if *closed && !q.is_empty() {
                                        q.push(q[0]);
                                    }
                                    shapes.push(tagged(Ln::Construct, q, Stroke::new(w, with_alpha(col, 220))));
                                }
                            }
                            for sg in &s.aux {
                                seg(shapes, *pr, *sg, mst);
                            }
                        }
                    }
                    match s.med {
                        _ if !full => {}
                        Med::Outline(_) => {}
                        // след плоскости в полях, где она проецирующая, — по габариту сечений
                        Med::Plane(pl) => {
                            let pts: Vec<V3> = s
                                .sec_a
                                .iter()
                                .chain(&s.sec_b)
                                .flat_map(|x| x.0.iter().copied())
                                .chain(s.pts.iter().copied())
                                .collect();
                            for pr in projs {
                                let f = crate::scene::Frame::main(*pr);
                                if pl.n.dot(f.n).abs() > 1e-9 || pts.is_empty() {
                                    continue;
                                }
                                let dir = pl.n.cross(f.n).normalized();
                                let (t0, t1) = pts
                                    .iter()
                                    .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.dot(dir)), h.max(p.dot(dir))));
                                let base = pl.n * pl.d;
                                let (qa, qb) = (m.map(*pr, base + dir * (t0 - 8.0)), m.map(*pr, base + dir * (t1 + 8.0)));
                                shapes.push(Shape::line_segment([qa, qb], mst));
                                if st.show_labels {
                                    // у левого конца горизонтального следа, у верхнего — вертикального
                                    let d = qb - qa;
                                    let (end, dir) = if d.x.abs() >= d.y.abs() {
                                        (if qa.x < qb.x { qa } else { qb }, Vec2::new(-1.0, 0.0))
                                    } else {
                                        (if qa.y < qb.y { qa } else { qb }, Vec2::new(0.0, -1.0))
                                    };
                                    labels.push(Lbl::at(end, dir, sub(&s.name, pr.index()), font.clone(), acc));
                                }
                            }
                        }
                        // сфера — окружность (в поле, где плоскость осей ему параллельна)
                        Med::Sphere(c, r) => {
                            for pr in projs.iter().filter(|pr| in_field(s.field, **pr)) {
                                let f = crate::scene::Frame::main(*pr);
                                let mut q: Vec<Pos2> =
                                    crate::surfaces::circle(c, f.n, r, 96).iter().map(|p| m.map(*pr, *p)).collect();
                                let Some(at) = q.iter().copied().max_by(|a, b| (a.x - a.y).total_cmp(&(b.x - b.y))) else { continue };
                                q.push(q[0]);
                                shapes.push(tagged(Ln::Construct, q, mst));
                                if st.show_labels && (cur || cnt <= 4 || k + 1 == cnt) {
                                    labels.push(Lbl::at(at, Vec2::new(1.0, -1.0), sub(&s.name, pr.index()), font.clone(), acc));
                                }
                                // свой центр у эксцентрической сферы
                                if let Some(oc) = s.center {
                                    let q = m.map(*pr, oc);
                                    top.push(Shape::circle_stroke(q, 2.8, Stroke::new(1.3, acc)));
                                    if st.show_labels && (cur || upto == 0) {
                                        let nm = format!("O{}", &s.name[s.name.char_indices().nth(1).map(|x| x.0).unwrap_or(0)..]);
                                        labels.push(Lbl::at(q, Vec2::new(-1.0, 1.0), sub(&nm, pr.index()), font.clone(), acc));
                                    }
                                }
                            }
                        }
                    }
                    for p in &s.pts {
                        for pr in projs {
                            let q = m.map(*pr, *p);
                            if outline {
                                // точка на очерке — кружок с точкой
                                top.push(Shape::circle_stroke(q, 4.4, Stroke::new(1.4, acc)));
                                top.push(Shape::circle_filled(q, 2.0, acc));
                            } else {
                                top.push(Shape::circle_filled(q, if s.key { 3.4 } else { 2.8 }, acc));
                            }
                            if st.show_labels {
                                labels.push(Lbl::at(q, Vec2::new(1.0, -1.0), sub(&num.to_string(), pr.index()), font.clone(), acc));
                            }
                        }
                        num += 1;
                    }
                }
                if let Some(c) = bd.center {
                    for pr in projs {
                        let q = m.map(*pr, c);
                        top.push(Shape::circle_stroke(q, 3.2, Stroke::new(1.4, acc)));
                        if st.show_labels {
                            labels.push(Lbl::at(q, Vec2::new(-1.0, 1.0), sub("O", pr.index()), font.clone(), acc));
                        }
                    }
                }
            };
            // линии пересечения с выбранным способом — построение показывается всегда
            for o in scene.objects.iter().filter(|o| o.visible) {
                if let Def::SurfInter { a, b, step, .. } = o.def
                    && let Some(r) = crate::mediators::for_object(scene, geo, o.id)
                    && let Ok(bd) = r.as_ref()
                {
                    draw_build(&mut shapes, &mut top, &mut labels, bd, obj_color(a), obj_color(b), step);
                }
            }
            for o in scene.objects.iter().filter(|o| o.visible && selected.contains(&o.id)) {
                match o.def {
                    // прямая ∩ поверхность: вспомогательная проецирующая плоскость через прямую,
                    // её сечение поверхности пересекает прямую в искомых точках
                    Def::PointLS { line, surf, .. } => {
                        let Some(t) = tris(surf) else { continue };
                        let d = match geo.get(&line) {
                            Some(Geo::Segment(a, b)) => *b - *a,
                            Some(Geo::Line(l)) => l.d,
                            _ => continue,
                        };
                        let Some(p0) = geo.get(&line).and_then(|g| g.as_line()).map(|l| l.p) else { continue };
                        let n = if d.cross(V3::Z).len() > 1e-6 * d.len() { d.cross(V3::Z) } else { d.cross(V3::Y) };
                        let Some(pl) = crate::geom::Plane3::from_point_normal(p0, n) else { continue };
                        let parts = slice(&t, pl);
                        draw_parts(&mut shapes, &parts, aux_st);
                        if st.show_labels
                            && let Some((pts, _)) = parts.first()
                            && let Some(p) = pts.iter().max_by(|a, b| a.z.total_cmp(&b.z))
                        {
                            let pr = if n.z.abs() < 1e-9 { Proj::V } else { Proj::H };
                            labels.push(Lbl::at(m.map(pr, *p), Vec2::new(1.0, -1.0), "сечение Σ".into(), font.clone(), acc));
                        }
                    }
                    // точка на поверхности: параллель — сечение плоскостью уровня через точку
                    Def::PointSurf { surf, .. } => {
                        let (Some(t), Some(p)) = (tris(surf), geo.get(&o.id).and_then(|g| g.as_point())) else { continue };
                        let parts = slice(&t, crate::geom::Plane3 { n: V3::Z, d: p.z });
                        draw_parts(&mut shapes, &parts, aux_st);
                        level_trace(&mut shapes, &mut labels, &[&parts], p.z, "Σ");
                    }
                    // поверхность ∩ поверхность без выбранного способа: подсказка —
                    // горизонтальные плоскости-посредники
                    Def::SurfInter { a, b, method: crate::scene::InterMethod::None, meds, .. } => {
                        let hint = crate::scene::InterMethod::Planes(crate::scene::Axis::Z);
                        if let Ok(bd) = crate::mediators::build(scene, geo, o.id, a, b, hint, meds).as_ref() {
                            draw_build(&mut shapes, &mut top, &mut labels, bd, obj_color(a), obj_color(b), 0);
                        }
                    }
                    _ => {}
                }
            }
        }

        // кривые Безье: опорная ломаная штрихом во всех полях
        for o in scene.objects.iter().filter(|o| o.visible) {
            if let Def::Bezier { pts } = &o.def {
                let ctrl: Vec<V3> = pts.iter().filter_map(|p| geo.get(p).and_then(|x| x.as_point())).collect();
                if ctrl.len() != pts.len() {
                    continue;
                }
                let ls = Stroke::new(0.8, with_alpha(color(o.color), 150));
                let mut frames = vec![crate::scene::Frame::main(Proj::H), crate::scene::Frame::main(Proj::V)];
                if st.show_p3 {
                    frames.push(crate::scene::Frame::main(Proj::W));
                }
                frames.extend(geo.values().filter_map(|g| match g {
                    Geo::Aux(ag) => Some(ag.frame),
                    _ => None,
                }));
                for f in frames {
                    let q: Vec<Pos2> = ctrl.iter().map(|p| m.map2(f.epure_of(*p))).collect();
                    shapes.push(tagged(Ln::Construct, q, ls));
                }
            }
        }
        // способ вращения: дуги — траектории точек в поле плоскости вращения
        for o in scene.objects.iter().filter(|o| o.visible) {
            if let Def::PointRot { p, c, plane, angle } = o.def
                && let (Some(f), Some(pc), Some(pp)) =
                    (plane.frame(geo), geo.get(&c).and_then(|x| x.as_point()), geo.get(&p).and_then(|x| x.as_point()))
            {
                let st = Stroke::new(0.9, link_color());
                shapes.extend(rot_arc(&m, &f, pc, pp, angle, st));
                // на смежной плоскости проекция точки движется по прямой ∥ оси
                let partner = match plane {
                    crate::scene::RotPlane::Main(Proj::V) => Some(crate::scene::Frame::main(Proj::H)),
                    crate::scene::RotPlane::Main(_) => Some(crate::scene::Frame::main(Proj::V)),
                    crate::scene::RotPlane::Aux(a) => match geo.get(&a) {
                        Some(Geo::Aux(ag)) => Some(ag.base_frame),
                        _ => None,
                    },
                };
                if let (Some(pf), Some(q)) = (partner, geo.get(&o.id).and_then(|x| x.as_point())) {
                    let (a, b) = (m.map2(pf.epure_of(pp)), m.map2(pf.epure_of(q)));
                    shapes.push(tagged(Ln::Construct, vec![a, b], st));
                }
            }
        }
        // плоскопараллельное перемещение: на смежной плоскости точки движутся по прямым ∥ оси
        for o in scene.objects.iter().filter(|o| o.visible) {
            if let Def::PointMove { p, plane, .. } = o.def
                && let (Some(pp), Some(q)) = (geo.get(&p).and_then(|x| x.as_point()), geo.get(&o.id).and_then(|x| x.as_point()))
            {
                let partner = match plane {
                    crate::scene::RotPlane::Main(Proj::V) => Some(crate::scene::Frame::main(Proj::H)),
                    crate::scene::RotPlane::Main(_) => Some(crate::scene::Frame::main(Proj::V)),
                    crate::scene::RotPlane::Aux(a) => match geo.get(&a) {
                        Some(Geo::Aux(ag)) => Some(ag.base_frame),
                        _ => None,
                    },
                };
                if let Some(pf) = partner {
                    let (a, b) = (m.map2(pf.epure_of(pp)), m.map2(pf.epure_of(q)));
                    shapes.push(tagged(Ln::Construct, vec![a, b], Stroke::new(0.9, link_color())));
                }
            }
        }
        // способ совмещения: ось (след или линия уровня), пути точек ⊥ оси и — для выбранной
        // точки — построение радиуса прямоугольным треугольником
        {
            use crate::scene::{align_axis, proj_normal};
            let pt = |id: Id| geo.get(&id).and_then(|x| x.as_point());
            type AlignKey = (Id, u8, Option<Id>, bool);
            let mut axes: HashMap<AlignKey, (Line3, Proj, Vec<f64>)> = HashMap::new();
            let acc = Color32::from_rgb(214, 120, 30);
            for o in scene.objects.iter().filter(|o| o.visible) {
                let Def::PointAlign { p, plane, onto, level, flip, back, .. } = o.def else { continue };
                if onto == Proj::W && !st.show_p3 {
                    continue;
                }
                let (Some(Geo::Plane(pl, _)), Some(pp), Some(q)) = (geo.get(&plane), pt(p), pt(o.id)) else { continue };
                let h = level.and_then(pt).map(|k| k.dot(proj_normal(onto))).unwrap_or(0.0);
                let Ok((axis, ang)) = align_axis(*pl, onto, h, flip) else { continue };
                let full = crate::surfaces::rotate(pp, axis, if back { -ang } else { ang });
                // точка на плоскости и её совмещённое положение
                let (on, al) = if back { (full, pp) } else { (pp, full) };
                let foot = axis.p + axis.d * axis.d.dot(on - axis.p);
                let mp = |x: V3| m.map(onto, x);
                let ls = Stroke::new(0.9, link_color());
                shapes.push(tagged(Ln::Construct, vec![mp(on), mp(foot), mp(al)], ls));
                if (q - al).len() > 1e-6 && (q - on).len() > 1e-6 {
                    // промежуточное положение
                    top.push(Shape::circle_stroke(mp(q), 4.0, Stroke::new(1.2, acc)));
                }
                axes.entry((plane, onto as u8, level, flip))
                    .or_insert((axis, onto, Vec::new()))
                    .2
                    .push(axis.d.dot(on - axis.p));
                if selected.contains(&o.id) || selected.contains(&p) {
                    // катеты: проекция радиуса и разность высот; гипотенуза — радиус вращения
                    let e = proj_normal(onto);
                    let dh = (on - foot).dot(e).abs();
                    let (f2, o2, a2) = (mp(foot), mp(on), mp(al));
                    let along = (mp(foot + axis.d) - f2).normalized();
                    let t = o2 + along * (dh * m.s as f64) as f32;
                    let st2 = Stroke::new(1.3, acc);
                    shapes.push(Shape::line_segment([o2, t], st2));
                    shapes.push(Shape::line_segment([f2, t], st2));
                    // дуга радиуса R из конца гипотенузы до совмещённой точки
                    let r = (t - f2).length();
                    let (a0, a1) = ((t - f2).angle(), (a2 - f2).angle());
                    let mut d = a1 - a0;
                    while d > std::f32::consts::PI {
                        d -= std::f32::consts::TAU;
                    }
                    while d < -std::f32::consts::PI {
                        d += std::f32::consts::TAU;
                    }
                    let arc: Vec<Pos2> = (0..=24)
                        .map(|k| {
                            let a = a0 + d * k as f32 / 24.0;
                            f2 + Vec2::angled(a) * r
                        })
                        .collect();
                    shapes.push(tagged(Ln::Construct, arc, Stroke::new(0.9, st2.color)));
                    // прямой угол у проекции точки
                    let u = (f2 - o2).normalized() * 6.0;
                    let w = along * 6.0;
                    shapes.push(Shape::line(vec![o2 + u, o2 + u + w, o2 + w], Stroke::new(0.9, acc)));
                    if st.show_labels {
                        labels.push(Lbl::along(t + (f2 - t) * 0.5, f2 - t, "R".into(), font.clone(), acc));
                        labels.push(Lbl::along(o2 + (t - o2) * 0.5, t - o2, "Δ".into(), font.clone(), acc));
                    }
                }
            }
            // оси совмещения — по одной на совмещение, с запасом за крайние точки
            for (_, (axis, onto, ts)) in axes {
                let (lo, hi) = ts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| (a.min(*t), b.max(*t)));
                let pad = 15.0 + (hi - lo) * 0.1;
                let (a, b) = (axis.p + axis.d * (lo - pad), axis.p + axis.d * (hi + pad));
                shapes.push(Shape::line_segment([m.map(onto, a), m.map(onto, b)], Stroke::new(1.1, acc)));
            }
        }
        for (f, pc, pp, angle) in &overlay.rot_preview {
            shapes.extend(rot_arc(&m, f, *pc, *pp, *angle, Stroke::new(1.3, SELECT_COLOR)));
            let q = crate::scene::rotate_point(f, *pc, *pp, *angle);
            top.push(Shape::circle_stroke(m.map2(f.epure_of(q)), 5.0, Stroke::new(1.5, SELECT_COLOR)));
        }

        // размеры и надписи (ГОСТ 2.307, 2.316) — в чертёж и в экспорт
        {
            let (sh, tx, hits_a) = annotations(&m, scene, geo, &style, selected);
            for h in &hits_a {
                hits.push(Hit::Seg(h.a, h.b, h.id, Proj::H));
            }
            shapes.extend(sh);
            sheet_texts.extend(tx);
            self.annot_hits = hits_a;
        }
        // препятствия для подписей — всё нарисованное
        let mut obstacles = Obstacles::new(shapes[grid_n..].iter().chain(top.iter()), rect);
        // подсветка проекций на выбранные плоскости (меню замены плоскостей) — под чертежом
        for (hp, strong) in &overlay.hl_planes {
            if matches!(hp, HlPlane::Main(Proj::W)) && !st.show_p3 {
                continue;
            }
            painter.extend(plane_highlight(&m, scene, geo, *hp, *strong, rect));
        }
        // снимок для экспорта: всё нарисованное, кроме сетки
        let mut cap = std::mem::take(&mut self.capture).then(|| {
            let (o, s, page) = if st.sheet_mode {
                (pap(0.0, paper_h), style.mm, Some((paper_w as f64, paper_h as f64)))
            } else {
                (m.o, m.s, None)
            };
            crate::dxf::Capture {
                o,
                s,
                page,
                color: !st.sheet_mode || st.sheet_color,
                shapes: shapes[grid_n..].to_vec(),
                texts: sheet_texts.clone(),
            }
        });
        painter.extend(crate::gost::realize(shapes, &style));
        for t in &sheet_texts {
            painter.extend(crate::gost::text_shapes(t, &style));
        }
        let mut fixed: Vec<Lbl> = Vec::new();
        for (p, d, t) in axis_labels {
            fixed.push(Lbl::at(p, d, t.to_string(), afont.clone(), axis_color()));
        }
        for (p, d, t) in field_labels {
            fixed.push(Lbl::at(p, d, t.to_string(), field_font.clone(), fc));
        }
        if st.show_p3 {
            fixed.push(Lbl::at(m.o + Vec2::new(14.0, -12.0), Vec2::new(1.0, -1.0), "π₃".into(), field_font.clone(), fc));
        }
        if let Some(c) = &mut cap {
            c.shapes.extend(top.iter().cloned());
        }
        painter.extend(crate::gost::realize(top, &style));

        // --- строящаяся точка: первая проекция и линия связи
        if let Some((pr, a, b)) = overlay.pending {
            let p = match pr {
                Proj::H => V3::new(a, b, 0.0),
                Proj::V => V3::new(a, 0.0, b),
                Proj::W => V3::new(0.0, a, b),
            };
            let q = m.map(pr, p);
            let acc = Stroke::new(1.2, SELECT_COLOR);
            match pr {
                Proj::H | Proj::V => painter.extend(Shape::dashed_line(
                    &[Pos2::new(q.x, rect.top()), Pos2::new(q.x, rect.bottom())],
                    acc,
                    6.0,
                    4.0,
                )),
                Proj::W => painter.extend(Shape::dashed_line(
                    &[Pos2::new(rect.left(), q.y), Pos2::new(rect.right(), q.y)],
                    acc,
                    6.0,
                    4.0,
                )),
            }
            painter.circle_filled(q, 5.0, SELECT_COLOR);
        }

        // --- ось перехода, по которой строится точка
        if let Some((o, d)) = overlay.hl_axis {
            let a = m.map2(o);
            let b = m.map2((o.0 + d.0, o.1 + d.1));
            let dir = (b - a).normalized();
            let len = rect.width() + rect.height();
            let on_line = |q: Pos2| (q - a).dot(dir.rot90()).abs() < 1.0;
            let seg = axis_segs
                .iter()
                .find(|(p, q)| on_line(*p) && on_line(*q))
                .copied()
                .unwrap_or((a - dir * len * 2.0, a + dir * len * 2.0));
            painter.line_segment([seg.0, seg.1], Stroke::new(6.0, with_alpha(Color32::from_rgb(33, 150, 243), 90)));
        }
        if let Some((w, d)) = overlay.pending_link {
            let q = m.map2(w);
            let b = m.map2((w.0 + d.0, w.1 + d.1));
            let dir = (b - q).normalized();
            let len = rect.width() + rect.height();
            painter.extend(Shape::dashed_line(&[q - dir * len, q + dir * len], Stroke::new(1.2, SELECT_COLOR), 6.0, 4.0));
            painter.circle_filled(q, 5.0, SELECT_COLOR);
        }

        // --- подписи проекций точек (совпавшие — одной подписью)
        let mut groups: Vec<(Pos2, Vec<String>, Color32)> = Vec::new();
        // группы по клеткам 2×2 пикселя: соседи ищутся в 3×3 клетках, а не перебором
        let mut gcell: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        let key = |q: Pos2| ((q.x / 2.0).floor() as i32, (q.y / 2.0).floor() as i32);
        for (q, t, c) in point_labels {
            let k = key(q);
            let found = (-1..=1)
                .flat_map(|dx| (-1..=1).map(move |dy| (k.0 + dx, k.1 + dy)))
                .filter_map(|kk| gcell.get(&kk))
                .flatten()
                .copied()
                .filter(|&gi| (groups[gi].0 - q).length() < 1.5)
                .min();
            match found.map(|gi| &mut groups[gi]) {
                Some(g) => {
                    if !g.1.contains(&t) {
                        g.1.push(t);
                        g.2 = axis_color();
                    }
                }
                None => {
                    gcell.entry(k).or_default().push(groups.len());
                    groups.push((q, vec![t], c));
                }
            }
        }
        // порядок размещения: оси, точки, линии и прочее
        let mut all: Vec<Lbl> = fixed;
        for (q, names, c) in groups {
            all.push(Lbl::at(q, Vec2::new(1.0, -1.0), names.join(" ≡ "), font.clone(), c));
        }
        all.extend(labels);
        // пока масштаб меняется, подписи едут за якорями; полная раскладка — после паузы
        let zooming = {
            let since = ui.input(|i| i.time) - self.last_zoom;
            since < 0.3 && !self.capture
        };
        if zooming {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(320));
        }
        let mut placed = place_labels(&painter, all, &mut obstacles, cap.as_mut().map(|c| &mut c.texts), &style, (m.o, self.busy(), zooming), &mut self.label_cache);
        if cap.is_some() {
            self.captured = cap;
        }

        // --- первая точка новой оси дополнительной плоскости проекций
        if let Some(w) = overlay.aux_first {
            let q = m.map2(w);
            let acc = Stroke::new(1.4, SELECT_COLOR);
            if let Some(h) = hover {
                let d = (h - q).normalized();
                let len = rect.width() + rect.height();
                painter.extend(Shape::dashed_line(&[q - d * len, q + d * len], acc, 8.0, 4.0));
            }
            painter.circle_filled(q, 5.0, SELECT_COLOR);
        }

        // --- строящийся отрезок/прямая: от начальной точки к курсору в поле под курсором
        if let (Some(p0), Some(h)) = (overlay.rubber, hover)
            && rect.contains(h)
        {
            let pr = field_at(&m, h, st.show_p3);
            let q = m.map(pr, p0);
            painter.extend(Shape::dashed_line(&[q, h], Stroke::new(1.4, SELECT_COLOR), 6.0, 4.0));
            painter.circle_stroke(q, 6.0, Stroke::new(1.5, SELECT_COLOR));
        }

        // --- строящаяся линия построения: от первой точки к курсору
        if let (Some(w), Some(h)) = (overlay.ep_first, hover)
            && rect.contains(h)
        {
            let q = m.map2(w);
            painter.extend(Shape::dashed_line(&[q, h], Stroke::new(1.4, SELECT_COLOR), 6.0, 4.0));
            painter.circle_stroke(q, 6.0, Stroke::new(1.5, SELECT_COLOR));
        }

        // --- подписи ограничений — в поле своей проекции (не поверх подписей объектов)
        for n in &overlay.notes {
            if n.proj == Proj::W && !st.show_p3 {
                continue;
            }
            let q = m.map(n.proj, n.at) + Vec2::new(10.0, 10.0);
            let r = note_label(&painter, q, n, &mut placed);
            out.note_rects.push((n.cid, r));
        }

        let linear: std::collections::HashSet<Id> = scene
            .objects
            .iter()
            .filter(|o| o.def.kind() == crate::scene::Kind::Linear)
            .map(|o| o.id)
            .collect();
        // --- поиск объекта под курсором
        let pick = |pos: Pos2, only_free: bool| -> Option<(Id, Proj)> {
            let mut best: Option<(f32, Id, Proj)> = None;
            for h in &hits {
                if let Hit::Point(q, id, pr, free) = h {
                    if only_free && !free {
                        continue;
                    }
                    let d = (*q - pos).length();
                    if d < 9.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, *id, *pr));
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        };
        let pick_any = |pos: Pos2| -> Option<(Id, Proj)> {
            if let Some(hit) = pick(pos, false) {
                return Some(hit);
            }
            if overlay.placing {
                // в режиме построения точки фон важнее плоскостей
                let near_line = hits.iter().any(|h| {
                    matches!(h, Hit::Seg(a, b, id, _) if dist_to_seg(pos, *a, *b) < 6.0
                        && linear.contains(id))
                });
                if !near_line {
                    return None;
                }
            }
            let mut best: Option<(f32, Id, Proj)> = None;
            for h in &hits {
                if let Hit::Seg(a, b, id, pr) = h {
                    let d = dist_to_seg(pos, *a, *b);
                    // линейные объекты приоритетнее плоскостей
                    let d = if linear.contains(id) { d - 1.5 } else { d };
                    if d < 6.0 && best.is_none_or(|x| d < x.0) {
                        best = Some((d, *id, *pr));
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        };

        // --- ввод
        // ось доп. плоскости под курсором (её можно сдвинуть перетаскиванием)
        let aux_axis_at = |pos: Pos2| -> Option<Id> {
            if overlay.placing {
                return None;
            }
            hits.iter()
                .filter_map(|h| match h {
                    Hit::Seg(a, b, id, _) if matches!(geo.get(id), Some(Geo::Aux(_))) => {
                        Some((dist_to_seg(pos, *a, *b), *id))
                    }
                    _ => None,
                })
                .filter(|x| x.0 < 6.0)
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .map(|x| x.1)
        };
        // жесты двумя пальцами (планшет): щипок — масштаб, сдвиг — панорама
        let touch = ui.input(|i| i.multi_touch()).filter(|t| rect.contains(t.center_pos));
        if let Some(t) = touch {
            self.drag_point = None;
            self.drag_axis = None;
            self.offset += t.translation_delta;
            let new_scale = (self.scale * t.zoom_delta).clamp(0.2, 60.0);
            let k = new_scale / self.scale;
            let o = rect.center() + self.offset;
            self.offset = t.center_pos + (o - t.center_pos) * k - rect.center();
            if new_scale != self.scale {
                self.last_zoom = ui.input(|i| i.time);
            }
            self.scale = new_scale;
        }
        if resp.drag_started() && touch.is_none() {
            let origin = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
            self.drag_point = origin.and_then(|p| pick(p, true));
            self.drag_axis = if self.drag_point.is_none() { origin.and_then(aux_axis_at) } else { None };
            // размер или надпись: перетаскивание за текст или размерную линию
            self.drag_annot = if self.drag_point.is_none() && self.drag_axis.is_none() {
                origin.and_then(|p| self.annot_hits.iter().find(|h| h.area.contains(p) || dist_to_seg(p, h.a, h.b) < 5.0).map(|h| h.id))
            } else {
                None
            };
        }
        if touch.is_some() {
            // во время жеста одиночное перетаскивание не действует
        } else if resp.dragged()
            && let Some(id) = self.drag_axis
        {
            if let Some(Geo::Aux(ag)) = geo.get(&id) {
                // сдвиг только по нормали к оси
                let dl = resp.drag_delta() / m.s;
                let n = ag.frame.dv;
                let k = dl.x as f64 * n.0 + dl.y as f64 * n.1;
                let d = (n.0 * k, n.1 * k);
                let bf = &ag.base_frame;
                scene.shift_aux(id, (d.0 * bf.du.0 + d.1 * bf.du.1, d.0 * bf.dv.0 + d.1 * bf.dv.1));
                out.axis_moved = true;
            }
        } else if resp.dragged()
            && let Some(id) = self.drag_annot
        {
            let delta = resp.drag_delta() / m.s;
            let pos = resp.interact_pointer_pos();
            let (pa, pb) = match scene.get(id).map(|o| &o.def) {
                Some(Def::Dim { a, b, .. }) => (a.resolve(geo), b.resolve(geo)),
                _ => (None, None),
            };
            match scene.get_mut(id).map(|o| &mut o.def) {
                Some(Def::Dim { off, .. }) => {
                    if let (Some(pa), Some(pb), Some(pos)) = (pa, pb, pos) {
                        // относ размерной линии — проекция курсора на нормаль к ab
                        let (qa, qb) = (m.map2(pa), m.map2(pb));
                        let d = (qb - qa).normalized();
                        let n = Vec2::new(d.y, -d.x);
                        let mut v = ((pos - qa).dot(n) / m.s) as f64;
                        if st.snap > 0.0 {
                            v = (v / st.snap).round() * st.snap;
                        }
                        *off = v;
                        out.axis_moved = true;
                    }
                }
                Some(Def::Note { at: crate::scene::EpPt::Fixed(w), .. }) => {
                    w[0] += delta.x as f64;
                    w[1] += delta.y as f64;
                    out.axis_moved = true;
                }
                _ => {}
            }
        } else if resp.dragged() {
            match self.drag_point {
                Some((id, pr)) => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let mut move_drag = None;
                        let (mut a, mut b) = m.unmap(pr, pos);
                        if st.snap > 0.0 {
                            a = (a / st.snap).round() * st.snap;
                            b = (b / st.snap).round() * st.snap;
                        }
                        match scene.get_mut(id).map(|o| &mut o.def) {
                            Some(Def::Point { p }) => {
                                match pr {
                                    Proj::H => (p.x, p.y) = (a, b),
                                    Proj::V => (p.x, p.z) = (a, b),
                                    Proj::W => (p.y, p.z) = (a, b),
                                }
                                out.moved = Some((id, pr));
                            }
                            Some(Def::PointSurf { proj, uv, .. }) if *proj == pr => {
                                *uv = (a, b);
                                out.moved = Some((id, pr));
                            }
                            Some(Def::PointMove { plane: crate::scene::RotPlane::Main(mp), c, angle, shift, .. }) if *mp == pr => {
                                if let Some(cur) = geo.get(&id).and_then(|x| x.as_point()) {
                                    let (w0, w1) = (m.unmap2(m.map(pr, cur)), m.unmap2(pos));
                                    let mut ns = (shift.0 + w1.0 - w0.0, shift.1 + w1.1 - w0.1);
                                    if st.snap > 0.0 {
                                        ns = ((ns.0 / st.snap).round() * st.snap, (ns.1 / st.snap).round() * st.snap);
                                    }
                                    move_drag = Some(((*c, *mp, *angle, *shift), ns));
                                }
                            }
                            _ => {}
                        }
                        // сдвиг — общий для всех точек этого перемещения
                        if let Some(((c0, p0, a0, s0), ns)) = move_drag {
                            for o in &mut scene.objects {
                                if let Def::PointMove { c, plane: crate::scene::RotPlane::Main(mp), angle, shift, .. } = &mut o.def
                                    && (*c, *mp, *angle, *shift) == (c0, p0, a0, s0)
                                {
                                    *shift = ns;
                                }
                            }
                            out.moved = Some((id, pr));
                        }
                    }
                }
                None => self.offset += resp.drag_delta(),
            }
        }
        if resp.drag_stopped() {
            self.drag_point = None;
            self.drag_axis = None;
            self.drag_annot = None;
        }
        if let Some(hp) = hover {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let k = (scroll * 0.0015).exp() * zoom;
            if touch.is_none() && (k - 1.0).abs() > 1e-4 {
                let new_scale = (self.scale * k).clamp(0.2, 60.0);
                let k = new_scale / self.scale;
                let o = rect.center() + self.offset;
                let o2 = hp + (o - hp) * k;
                self.offset = o2 - rect.center();
                if new_scale != self.scale {
                    self.last_zoom = ui.input(|i| i.time);
                }
                self.scale = new_scale;
            }
            if pick(hp, true).is_some() || self.drag_point.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            } else if self.drag_axis.is_some() || aux_axis_at(hp).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            } else if overlay.placing {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            // координаты под курсором
            let txt = if field_at(&m, hp, st.show_p3) == Proj::V {
                let (x, z) = m.unmap(Proj::V, hp);
                format!("π₂: x = {}, z = {}", fmt(x), fmt(z))
            } else if field_at(&m, hp, st.show_p3) == Proj::W {
                let (y, z) = m.unmap(Proj::W, hp);
                format!("π₃: y = {}, z = {}", fmt(y), fmt(z))
            } else {
                let (x, y) = m.unmap(Proj::H, hp);
                format!("π₁: x = {}, y = {}", fmt(x), fmt(y))
            };
            painter.text(
                rect.left_bottom() + Vec2::new(8.0, -6.0),
                Align2::LEFT_BOTTOM,
                txt,
                FontId::monospace(12.0),
                gray(90),
            );
        }
        painter.text(
            rect.left_top() + Vec2::new(8.0, 6.0),
            Align2::LEFT_TOP,
            crate::i18n::tr("Эпюр (комплексный чертёж)"),
            FontId::proportional(14.0),
            gray(70),
        );

        let note_at = |pos: Pos2| {
            out.note_rects
                .iter()
                .rev()
                .find(|(_, r)| r.contains(pos))
                .map(|(id, _)| *id)
        };
        if resp.double_clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && let Some(cid) = note_at(pos)
        {
            out.note_double = Some(cid);
            return out;
        }
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && let Some(cid) = note_at(pos)
        {
            out.note_click = Some(cid);
            return out;
        }
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let proj = field_at(&m, pos, st.show_p3);
            let (mut a, mut b) = m.unmap(proj, pos);
            if st.snap > 0.0 {
                a = (a / st.snap).round() * st.snap;
                b = (b / st.snap).round() * st.snap;
            }
            let hit = pick_any(pos);
            out.click = Some(Click2D {
                obj: hit.map(|h| h.0),
                obj_proj: hit.map(|h| h.1),
                proj,
                uv: (a, b),
                raw: m.unmap(proj, pos),
                epure: m.unmap2(pos),
            });
        }
        if resp.double_clicked() && !overlay.placing {
            self.reset();
        }
        out
    }

    /// Перетаскиваемая сейчас точка и поле, в котором её тянут.
    pub fn dragging(&self) -> Option<(Id, Proj)> {
        self.drag_point
    }
    /// Идёт перетаскивание точки или оси.
    pub fn busy(&self) -> bool {
        self.drag_point.is_some() || self.drag_axis.is_some() || self.drag_annot.is_some()
    }
}

use crate::scene::fmt;

/// Размер или надпись на эпюре: линия для выбора (`a`–`b`) и область, за которую
/// её перетаскивают.
#[derive(Clone, Debug)]
pub(crate) struct AnnotHit {
    id: Id,
    a: Pos2,
    b: Pos2,
    area: Rect,
}

/// Размеры (ГОСТ 2.307) и надписи с выносками (ГОСТ 2.316): тонкие линии, стрелки
/// и текст чертёжным шрифтом. На листе размеры — в миллиметрах бумаги (стрелка 3 мм,
/// шрифт 3,5 мм), на экране — в пикселях.
fn annotations(m: &Mapper, scene: &Scene, geo: &HashMap<Id, Geo>, style: &Style, selected: &[Id]) -> (Vec<Shape>, Vec<CapText>, Vec<AnnotHit>) {
    use crate::scene::EpPt;
    let (mut shapes, mut texts, mut hits) = (Vec::new(), Vec::new(), Vec::new());
    // «миллиметр» оформления: на листе — бумаги, на экране — ≈ 2,8 пикселя
    let u = if style.sheet { style.mm.max(0.5) } else { 2.8 };
    let (arrow, half, th, over, gap) = (3.0 * u, 0.5 * u, 3.5 * u, 2.0 * u, 1.0 * u);
    let res = |p: EpPt| p.resolve(geo).map(|w| m.map2(w));
    for o in scene.objects.iter().filter(|o| o.visible) {
        if !matches!(geo.get(&o.id), Some(Geo::Flat(..))) {
            continue;
        }
        let col = Color32::from_rgb(o.color[0], o.color[1], o.color[2]);
        let sel = selected.contains(&o.id);
        let stroke = Stroke::new(if sel { 1.8 } else { 0.9 }, col);
        let line = |pts: Vec<Pos2>, shapes: &mut Vec<Shape>| {
            if sel {
                shapes.push(Shape::line(pts.clone(), Stroke::new(6.0, with_alpha(SELECT_COLOR, 110))));
            }
            shapes.push(tagged(Ln::Thin, pts, stroke));
        };
        match &o.def {
            Def::Dim { a, b, off, text } => {
                let (Some(pa), Some(pb)) = (res(*a), res(*b)) else { continue };
                let len = (pb - pa).length();
                if len < 1e-3 {
                    continue;
                }
                let d = (pb - pa) / len;
                let n = Vec2::new(d.y, -d.x);
                let sh = n * (*off as f32 * m.s);
                let (da, db) = (pa + sh, pb + sh);
                // выносные линии — от точек до размерной линии и на 2 мм за неё
                let side = if *off >= 0.0 { n } else { -n };
                if (*off as f32 * m.s).abs() > 0.5 {
                    line(vec![pa, da + side * over], &mut shapes);
                    line(vec![pb, db + side * over], &mut shapes);
                }
                // размерная линия; стрелки внутрь, если хватает места, иначе — снаружи
                let inside = len > 2.0 * arrow + 2.0;
                if inside {
                    line(vec![da, db], &mut shapes);
                } else {
                    line(vec![da - d * (arrow * 2.5), db + d * (arrow * 2.5)], &mut shapes);
                }
                for (tip, dir) in [(da, if inside { d } else { -d }), (db, if inside { -d } else { d })] {
                    let (b1, b2) = (tip + dir * arrow + n * half, tip + dir * arrow - n * half);
                    shapes.push(Shape::convex_polygon(vec![tip, b1, b2], stroke.color, Stroke::NONE));
                    shapes.push(tagged(Ln::Thin, vec![tip, b1, b2, tip], Stroke::new(0.6, col)));
                }
                // размерное число над размерной линией, читается слева направо / снизу вверх
                let val = if text.trim().is_empty() {
                    let w = (a.resolve(geo), b.resolve(geo));
                    match w {
                        (Some(x), Some(y)) => fmt((x.0 - y.0).hypot(x.1 - y.1)),
                        _ => String::new(),
                    }
                } else {
                    text.clone()
                };
                let mut td = d;
                if td.x < -1e-3 || (td.x.abs() <= 1e-3 && td.y > 0.0) {
                    td = -td;
                }
                let up = Vec2::new(td.y, -td.x);
                let w = crate::gostfont::width(&val, th);
                let mid = da + (db - da) * 0.5;
                let pos = mid - td * (w * 0.5) + up * gap;
                texts.push(CapText { pos, h: th, text: val, color: col, angle: (-td.y).atan2(td.x) });
                let area = Rect::from_points(&[da, db, mid + up * (th + gap)]).expand(4.0);
                hits.push(AnnotHit { id: o.id, a: da, b: db, area });
            }
            Def::Note { at, text, leader } => {
                let Some(pt) = res(*at) else { continue };
                let w = crate::gostfont::width(text, th);
                texts.push(CapText { pos: pt, h: th, text: text.clone(), color: col, angle: 0.0 });
                let area = Rect::from_min_max(pt - Vec2::new(0.0, th + gap), pt + Vec2::new(w, gap)).expand(3.0);
                let (mut ha, mut hb) = (pt + Vec2::new(0.0, gap), pt + Vec2::new(w, gap));
                if let Some(target) = leader.and_then(res) {
                    // полка под надписью и выноска от ближнего её конца к точке
                    let (s0, s1) = (pt + Vec2::new(-u, gap), pt + Vec2::new(w + u, gap));
                    let near = if (target - s0).length() <= (target - s1).length() { s0 } else { s1 };
                    line(vec![s0, s1], &mut shapes);
                    line(vec![near, target], &mut shapes);
                    shapes.push(Shape::circle_filled(target, 0.6 * u, stroke.color));
                    (ha, hb) = (near, target);
                }
                hits.push(AnnotHit { id: o.id, a: ha, b: hb, area });
            }
            _ => {}
        }
    }
    (shapes, texts, hits)
}

/// Для тестов: тексты размеров и надписей (с углами) и их SVG при масштабе 1 пиксель
/// на единицу.
#[cfg(test)]
pub(crate) fn annotations_svg(scene: &Scene, geo: &HashMap<Id, Geo>) -> (Vec<(String, f32)>, String) {
    let m = Mapper { o: Pos2::new(400.0, 300.0), s: 1.0 };
    let (shapes, texts, _) = annotations(&m, scene, geo, &Style::screen(), &[]);
    let list = texts.iter().map(|t| (t.text.clone(), t.angle)).collect();
    let cap = crate::dxf::Capture { o: m.o, s: 1.0, page: None, color: true, shapes, texts };
    (list, crate::export::to_svg(&cap))
}

/// Цифра нижним индексом.
pub fn subscript(n: u8) -> char {
    ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'][(n % 10) as usize]
}

/// Отсечь отрезок прямоугольником (Лианг–Барски).
/// Штриховка по ГОСТ 2.306: тонкие параллельные линии под 45° к рамке с шагом
/// `step` внутри фигуры, ограниченной рёбрами `edges` (правило чёт-нечет — годится
/// и для нескольких контуров, и для «дырок»). Линии привязаны к точке `origin`,
/// чтобы штриховка не «плыла» при сдвиге вида.
fn hatch(edges: &[(Pos2, Pos2)], step: f32, origin: Pos2) -> Vec<(Pos2, Pos2)> {
    if edges.is_empty() || step <= 0.5 {
        return vec![];
    }
    // u — вдоль штриха (вверх-вправо на экране), w — поперёк
    let r = std::f32::consts::FRAC_1_SQRT_2;
    let (u, w) = (Vec2::new(r, -r), Vec2::new(r, r));
    let sw = |p: Pos2| (p - origin).dot(w);
    let (lo, hi) = edges.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (a, b)| {
        (lo.min(sw(*a)).min(sw(*b)), hi.max(sw(*a)).max(sw(*b)))
    });
    let (k0, k1) = ((lo / step).ceil() as i64, (hi / step).floor() as i64);
    if k1 < k0 || k1 - k0 > 3000 {
        return vec![];
    }
    let mut out = Vec::new();
    let mut ts: Vec<f32> = Vec::new();
    for k in k0..=k1 {
        let s = k as f32 * step;
        ts.clear();
        for (a, b) in edges {
            let (sa, sb) = (sw(*a), sw(*b));
            // полуоткрытый интервал: вершина на линии считается один раз
            if (sa <= s && s < sb) || (sb <= s && s < sa) {
                let p = *a + (*b - *a) * ((s - sa) / (sb - sa));
                ts.push((p - origin).dot(u));
            }
        }
        ts.sort_by(f32::total_cmp);
        for pair in ts.chunks_exact(2) {
            if pair[1] - pair[0] > 0.5 {
                let at = |t: f32| origin + w * s + u * t;
                out.push((at(pair[0]), at(pair[1])));
            }
        }
    }
    out
}

fn clip_to_rect(a: Pos2, b: Pos2, r: Rect) -> Option<(Pos2, Pos2)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [
        (-d.x, a.x - r.left()),
        (d.x, r.right() - a.x),
        (-d.y, a.y - r.top()),
        (d.y, r.bottom() - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    (t0 < t1).then(|| (a + d * t0, a + d * t1))
}

/// Подпись на чертеже: размещается рядом с `anchor`, не перекрывая другие
/// подписи и по возможности линии; рисуется на подложке цвета фона.
struct Lbl {
    anchor: Pos2,
    /// Предпочтительное направление смещения от `anchor`.
    pref: Vec2,
    /// Для подписей линий: направление линии (подпись можно сдвигать вдоль неё).
    along: Option<Vec2>,
    text: String,
    font: FontId,
    color: Color32,
}

impl Lbl {
    fn at(anchor: Pos2, pref: Vec2, text: String, font: FontId, color: Color32) -> Self {
        Self { anchor, pref: pref.normalized(), along: None, text, font, color }
    }
    /// Подпись линии у точки `anchor` с направлением линии `dir`.
    fn along(anchor: Pos2, dir: Vec2, text: String, font: FontId, color: Color32) -> Self {
        let d = dir.normalized();
        // сбоку от линии, по возможности сверху
        let mut n = d.rot90();
        if n.y > 0.0 {
            n = -n;
        }
        Self { anchor, pref: n, along: Some(d), text, font, color }
    }
}

/// Отрезки и кружки уже нарисованного — препятствия для подписей (с сеткой для скорости).
struct Obstacles {
    segs: Vec<(Pos2, Pos2)>,
    dots: Vec<(Pos2, f32)>,
    cell: f32,
    /// Номера отрезков и точек, задевающих клетку сетки.
    grid: HashMap<(i32, i32), (Vec<u32>, Vec<u32>)>,
    /// Точки большого радиуса (не разложены по сетке) — проверяются все.
    big_dots: Vec<u32>,
    /// Метки «уже посчитан» для отрезков: номер запроса, в котором отрезок встречен.
    mark: std::cell::RefCell<(u32, Vec<u32>)>,
    view: Rect,
    /// Сетка построена (`build`).
    built: bool,
}

impl Obstacles {
    fn gather(sh: &Shape, segs: &mut Vec<(Pos2, Pos2)>, dots: &mut Vec<(Pos2, f32)>) {
        match sh {
            Shape::LineSegment { points, .. } => segs.push((points[0], points[1])),
            Shape::Path(p) => {
                for w in p.points.windows(2) {
                    segs.push((w[0], w[1]));
                }
                if p.closed && p.points.len() > 2 {
                    segs.push((p.points[p.points.len() - 1], p.points[0]));
                }
            }
            Shape::Circle(c) if c.radius > 0.0 => dots.push((c.center, c.radius)),
            Shape::Vec(v) => v.iter().for_each(|x| Self::gather(x, segs, dots)),
            _ => {}
        }
    }

    fn cells(&self, r: Rect) -> (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) {
        let c = self.cell;
        (
            (r.left() / c).floor() as i32..=(r.right() / c).floor() as i32,
            (r.top() / c).floor() as i32..=(r.bottom() / c).floor() as i32,
        )
    }

    fn new<'a>(shapes: impl Iterator<Item = &'a Shape>, view: Rect) -> Self {
        let mut segs = Vec::new();
        let mut dots = Vec::new();
        for sh in shapes {
            Self::gather(sh, &mut segs, &mut dots);
        }
        Self { cell: 40.0, grid: HashMap::new(), big_dots: Vec::new(), mark: Default::default(), segs, dots, view, built: false }
    }

    /// Отпечаток препятствий относительно точки `o` (для кэша раскладки подписей:
    /// при сдвиге вида он не меняется).
    fn fingerprint(&self, o: Pos2, h: &mut impl std::hash::Hasher) {
        for (a, b) in &self.segs {
            for v in [a.x - o.x, a.y - o.y, b.x - o.x, b.y - o.y] {
                h.write_u32(q(v));
            }
        }
        for (p, r) in &self.dots {
            for v in [p.x - o.x, p.y - o.y, *r] {
                h.write_u32(q(v));
            }
        }
    }

    /// Разложить препятствия по сетке (нужно только при пересчёте раскладки).
    fn build(&mut self) {
        if self.built {
            return;
        }
        self.built = true;
        let area = self.view.expand(20.0);
        let mut grid: HashMap<(i32, i32), (Vec<u32>, Vec<u32>)> = HashMap::new();
        for (i, (a, b)) in self.segs.iter().enumerate() {
            let Some((a, b)) = clip_to_rect(*a, *b, area) else { continue };
            let (xs, ys) = self.cells(Rect::from_two_pos(a, b));
            if xs.clone().count() * ys.clone().count() > 4000 {
                continue;
            }
            for x in xs {
                for y in ys.clone() {
                    grid.entry((x, y)).or_default().0.push(i as u32);
                }
            }
        }
        for (i, (p, rad)) in self.dots.iter().enumerate() {
            let r = Rect::from_center_size(*p, Vec2::splat(2.0 * rad));
            if !r.intersects(area) {
                continue;
            }
            let (xs, ys) = self.cells(r);
            if xs.clone().count() * ys.clone().count() > 16 {
                self.big_dots.push(i as u32);
                continue;
            }
            for x in xs {
                for y in ys.clone() {
                    grid.entry((x, y)).or_default().1.push(i as u32);
                }
            }
        }
        self.grid = grid;
        self.mark.borrow_mut().1 = vec![0; self.segs.len().max(self.dots.len())];
    }

    /// Сколько линий и точек (точка — за три) задевает прямоугольник. Считает не
    /// дальше `limit`: как только счёт превысил его, возвращает `limit + 1`.
    fn hits_upto(&self, r: Rect, limit: usize) -> usize {
        debug_assert!(self.built);
        let mut mark = self.mark.borrow_mut();
        let (stamp, seen) = &mut *mark;
        *stamp = stamp.wrapping_add(1);
        if *stamp == 0 {
            seen.iter_mut().for_each(|m| *m = 0);
            *stamp = 1;
        }
        let st = *stamp;
        let mut n = 0;
        let (xs, ys) = self.cells(r);
        let clamp = |h: (i32, i32)| (h.0.clamp(*xs.start(), *xs.end()), h.1.clamp(*ys.start(), *ys.end()));
        for x in xs.clone() {
            for y in ys.clone() {
                let Some((sv, dv)) = self.grid.get(&(x, y)) else { continue };
                for &i in sv {
                    let i = i as usize;
                    if seen[i] == st {
                        continue;
                    }
                    seen[i] = st;
                    let (a, b) = self.segs[i];
                    if a.x.max(b.x) < r.left() || a.x.min(b.x) > r.right() || a.y.max(b.y) < r.top() || a.y.min(b.y) > r.bottom() {
                        continue;
                    }
                    if clip_to_rect(a, b, r).is_some() {
                        n += 1;
                        if n > limit {
                            return n;
                        }
                    }
                }
                for &i in dv {
                    let (p, rad) = self.dots[i as usize];
                    // точка в нескольких клетках: считаем только в клетке её центра
                    // (или в первой клетке запроса, если центр вне его)
                    let home = ((p.x / self.cell).floor() as i32, (p.y / self.cell).floor() as i32);
                    if clamp(home) != (x, y) {
                        continue;
                    }
                    if r.expand(rad).contains(p) {
                        n += 3;
                        if n > limit {
                            return n;
                        }
                    }
                }
            }
        }
        for &i in &self.big_dots {
            let (p, rad) = self.dots[i as usize];
            if r.expand(rad).contains(p) {
                n += 3;
            }
        }
        n
    }
}

/// Размещённые подписи, разложенные по клеткам сетки (для быстрой проверки перекрытий).
#[derive(Default)]
struct Placed {
    rects: Vec<Rect>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    /// Метки «уже проверена» (номер запроса) — без повторов из соседних клеток.
    seen: Vec<u32>,
    stamp: u32,
}

impl Placed {
    const CELL: f32 = 64.0;
    fn cells(r: Rect) -> impl Iterator<Item = (i32, i32)> {
        let c = Self::CELL;
        let (x0, x1) = ((r.left() / c).floor() as i32, (r.right() / c).floor() as i32);
        let (y0, y1) = ((r.top() / c).floor() as i32, (r.bottom() / c).floor() as i32);
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }
    fn push(&mut self, r: Rect) {
        let i = self.rects.len() as u32;
        self.rects.push(r);
        if Self::cells(r).nth(256).is_some() {
            return; // огромная подпись — не раскладываем (на практике не бывает)
        }
        for k in Self::cells(r) {
            self.grid.entry(k).or_default().push(i);
        }
    }
    /// Сколько размещённых подписей перекрывает `r` (считает не дальше `limit`:
    /// при превышении возвращает `limit + 1`).
    fn overlaps_upto(&mut self, r: Rect, limit: usize) -> usize {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.iter_mut().for_each(|m| *m = 0);
            self.stamp = 1;
        }
        self.seen.resize(self.rects.len(), 0);
        let mut n = 0;
        for k in Self::cells(r) {
            let Some(v) = self.grid.get(&k) else { continue };
            for &i in v {
                let i = i as usize;
                if self.seen[i] == self.stamp {
                    continue;
                }
                self.seen[i] = self.stamp;
                if self.rects[i].intersects(r) {
                    n += 1;
                    if n > limit {
                        return n;
                    }
                }
            }
        }
        n
    }
}

/// Координата для отпечатка: с точностью 1/64 пикселя (сдвиг вида на дробное
/// число пикселей не должен менять отпечаток из-за округлений).
fn q(v: f32) -> u32 {
    (v * 64.0).round() as i32 as u32
}

/// Раскладка подписей прошлого кадра.
#[derive(Clone, Debug)]
struct LabelCache {
    /// Отпечаток всех подписей и препятствий (относительно начала координат эпюра).
    key: u64,
    /// Раскладка полная (не быстрая, сделанная при перетаскивании или масштабировании).
    full: bool,
    /// Для каждой подписи: её отпечаток, место относительно начала координат и
    /// нужна ли подложка (`None` — подпись не размещена).
    items: Vec<(u64, Option<(Rect, bool)>)>,
    /// Отпечатки текстов подписей и их смещения от якорей (для быстрой раскладки
    /// при масштабировании).
    offs: Vec<(u64, Option<(Vec2, bool)>)>,
}

/// Разместить подписи по очереди: каждая — в ближайшем к якорю месте, где она не
/// перекрывает уже размещённые подписи и задевает меньше всего линий. Возвращает
/// занятые прямоугольники (для подписей ограничений).
///
/// Раскладка дорогая, поэтому она запоминается в `cache` (относительно начала
/// координат `view.0`): если подписи и линии те же — при наведении мыши, сдвиге
/// вида, — она не пересчитывается. При перетаскивании (`view.1`) на месте остаются
/// подписи, которые не изменились, а заново размещаются только сдвинутые; полная
/// раскладка — когда перетаскивание закончено. При масштабировании (`view.2`)
/// подписи остаются на тех же смещениях от своих якорей.
fn place_labels(
    painter: &egui::Painter,
    labels: Vec<Lbl>,
    obst: &mut Obstacles,
    mut out: Option<&mut Vec<CapText>>,
    style: &Style,
    (o, dragging, zooming): (Pos2, bool, bool),
    cache: &mut Option<LabelCache>,
) -> Vec<Rect> {
    use std::hash::{Hash, Hasher};
    let bg = if style.sheet { with_alpha(Color32::WHITE, 215) } else { with_alpha(bg_color(), 215) };
    // на листе — чертёжный шрифт: 5 мм для осей, 3,5 мм для остального
    let cap_h = |l: &Lbl| if l.font.size >= 15.5 { 5.0 } else { 3.5 } * style.mm;
    let galleys: Vec<_> = labels.iter().map(|l| painter.layout_no_wrap(l.text.clone(), l.font.clone(), l.color)).collect();
    let sizes: Vec<Vec2> = labels
        .iter()
        .zip(&galleys)
        .map(|(l, g)| {
            if style.sheet {
                let h = cap_h(l);
                Vec2::new(crate::gostfont::width(&l.text, h) + h * 0.6, h * 1.8)
            } else {
                g.size() + Vec2::new(4.0, 0.0)
            }
        })
        .collect();
    let lkeys: Vec<u64> = labels
        .iter()
        .zip(&sizes)
        .map(|(l, sz)| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            let al = l.along.unwrap_or(Vec2::splat(9.0));
            for v in [l.anchor.x - o.x, l.anchor.y - o.y, l.pref.x, l.pref.y, al.x, al.y, sz.x, sz.y] {
                h.write_u32(q(v));
            }
            l.text.hash(&mut h);
            h.finish()
        })
        .collect();
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        h.write_u8(style.sheet as u8);
        h.write_u32(style.mm.to_bits());
        lkeys.hash(&mut h);
        obst.fingerprint(o, &mut h);
        h.finish()
    };
    let texts: Vec<u64> = labels
        .iter()
        .map(|l| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            l.text.hash(&mut h);
            h.finish()
        })
        .collect();
    let off = o.to_vec2();
    let mut fast = dragging || zooming;
    let items: Vec<(u64, Option<(Rect, bool)>)> = match cache.take() {
        Some(c) if c.key == key && (c.full || fast) => {
            fast = !c.full;
            c.items
        }
        prev => {
            // при масштабировании подписи с теми же текстами остаются на прежних
            // смещениях от своих якорей; заново размещаются только новые (вошедшие в вид)
            let mut zoom_keep: Option<Vec<Option<Option<(Rect, bool)>>>> = None;
            if let Some(c) = prev.as_ref().filter(|_| zooming) {
                let mut m: HashMap<u64, Vec<Option<(Vec2, bool)>>> = HashMap::new();
                for (t, d) in c.offs.iter().rev() {
                    m.entry(*t).or_default().push(*d);
                }
                zoom_keep = Some(
                    labels
                        .iter()
                        .zip(&sizes)
                        .zip(&texts)
                        .map(|((l, sz), t)| {
                            let d = m.get_mut(t).and_then(|v| v.pop())?;
                            Some(d.map(|(d, u)| (Rect::from_min_size(l.anchor + d, *sz), u)))
                        })
                        .collect(),
                );
            }
            let laid: Vec<Option<(Rect, bool)>> = match zoom_keep {
                Some(z) if z.iter().all(|x| x.is_some()) => z.into_iter().flatten().collect(),
                z => {
                    // препятствия раскладываются по сетке только при пересчёте
                    obst.build();
                    // при перетаскивании — места неизменившихся подписей из прошлого кадра
                    let keep: Option<HashMap<u64, Vec<Option<(Rect, bool)>>>> = match z {
                        Some(z) => {
                            let mut m: HashMap<u64, Vec<_>> = HashMap::new();
                            for (k, r) in lkeys.iter().zip(z).rev() {
                                if let Some(r) = r {
                                    m.entry(*k).or_default().push(r);
                                }
                            }
                            Some(m)
                        }
                        None => prev.filter(|_| dragging).map(|c| {
                            let mut m: HashMap<u64, Vec<_>> = HashMap::new();
                            for (k, r) in c.items.into_iter().rev() {
                                m.entry(k).or_default().push(r.map(|(r, b)| (r.translate(off), b)));
                            }
                            m
                        }),
                    };
                    layout_labels(&labels, &sizes, obst, style, keep, &lkeys)
                }
            };
            lkeys.iter().copied().zip(laid.into_iter().map(|x| x.map(|(r, b)| (r.translate(-off), b)))).collect()
        }
    };
    let mut rects = Vec::new();
    for ((l, galley), (_, slot)) in labels.iter().zip(galleys).zip(&items) {
        let Some((r, under)) = *slot else { continue };
        let r = r.translate(off);
        // подложка — только если подпись всё же пересекает линию: на заливке
        // плоскости или фоне лишняя плашка заметна (особенно в тёмной теме)
        if under {
            painter.rect_filled(r, 3.0, bg);
        }
        let ct = if style.sheet {
            let h = cap_h(l);
            CapText { pos: Pos2::new(r.min.x + h * 0.25, r.center().y + h * 0.5), h, text: l.text.clone(), color: l.color, angle: 0.0 }
        } else {
            let size = l.font.size;
            CapText { pos: Pos2::new(r.min.x + 2.0, r.max.y - size * 0.22), h: size * 0.68, text: l.text.clone(), color: l.color, angle: 0.0 }
        };
        if style.sheet {
            painter.extend(crate::gost::text_shapes(&ct, style));
        } else {
            painter.galley(r.min + Vec2::new(2.0, 0.0), galley, l.color);
        }
        if let Some(o) = out.as_deref_mut() {
            o.push(ct);
        }
        rects.push(r);
    }
    let offs = labels.iter().zip(&items).zip(texts).map(|((l, (_, s)), t)| (t, s.map(|(r, u)| (r.min + off - l.anchor, u)))).collect();
    *cache = Some(LabelCache { key, full: !fast, items, offs });
    rects
}

/// Расчёт раскладки подписей (см. `place_labels`).
/// `keep` — места подписей прошлого кадра по их отпечаткам: подпись с тем же
/// отпечатком остаётся на месте, если оно не занято.
fn layout_labels(
    labels: &[Lbl],
    sizes: &[Vec2],
    obst: &Obstacles,
    style: &Style,
    mut keep: Option<HashMap<u64, Vec<Option<(Rect, bool)>>>>,
    lkeys: &[u64],
) -> Vec<Option<(Rect, bool)>> {
    let mut placed = Placed::default();
    let gaps: [f32; 3] = if style.sheet { [1.0, 2.5, 5.0].map(|g| (g * style.mm).max(3.0)) } else { [5.0, 14.0, 26.0] };
    let dirs: Vec<Vec2> = (0..8)
        .map(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_4;
            Vec2::new(a.cos(), a.sin())
        })
        .collect();
    // сначала — подписи, оставшиеся на прежних местах; затем размещаются остальные
    let mut res: Vec<Option<Option<(Rect, bool)>>> = lkeys
        .iter()
        .map(|lk| {
            let prev = keep.as_mut().and_then(|m| m.get_mut(lk)).and_then(|v| v.pop())?;
            Some(prev.map(|(r, _)| {
                placed.push(r);
                (r, obst.hits_upto(r.shrink(1.0), 0) > 0)
            }))
        })
        .collect();
    for ((l, &size), slot) in labels.iter().zip(sizes).zip(res.iter_mut()) {
        if slot.is_some() {
            continue;
        }
        let mut cands: Vec<(Pos2, f32)> = Vec::new(); // (якорь, штраф за удалённость)
        let slides: &[f32] = if l.along.is_some() { &[0.0, 18.0, -18.0, 36.0, -36.0, 60.0, -60.0] } else { &[0.0] };
        for (si, sl) in slides.iter().enumerate() {
            let base = l.anchor + l.along.unwrap_or(Vec2::ZERO) * *sl;
            for (ri, gap) in gaps.iter().enumerate() {
                let mut ds = vec![l.pref];
                if l.along.is_some() {
                    ds.push(-l.pref);
                } else {
                    ds.extend(dirs.iter().copied());
                }
                for (di, d) in ds.iter().enumerate() {
                    if *d == Vec2::ZERO {
                        continue;
                    }
                    // ближайший к якорю край — на расстоянии gap
                    let half = d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0;
                    let c = base + *d * (gap + half);
                    cands.push((c, si as f32 * 1.5 + ri as f32 * 2.0 + if di == 0 { 0.0 } else { 0.8 }));
                }
            }
        }
        let mut best: Option<(f32, Rect)> = None;
        for (c, pen) in cands {
            let r = Rect::from_center_size(c, size);
            // ветви и границы: перекрытий и задетых линий — не больше, чем позволяет лучший счёт
            let max_over = best.map_or(usize::MAX - 4, |(b, _)| ((b - pen).max(0.0) / 1000.0) as usize);
            let over = placed.overlaps_upto(r, max_over);
            if over > max_over {
                continue;
            }
            let base = over as f32 * 1000.0 + pen;
            let limit = match best {
                Some((b, _)) if base >= b => continue,
                Some((b, _)) => ((b - base) / 6.0) as usize,
                None => usize::MAX - 4,
            };
            let score = base + obst.hits_upto(r.shrink(1.0), limit) as f32 * 6.0;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, r));
            }
            if score < 1.0 {
                break;
            }
        }
        *slot = Some(best.map(|(_, r)| {
            placed.push(r);
            (r, obst.hits_upto(r.shrink(1.0), 0) > 0)
        }));
    }
    res.into_iter().map(Option::flatten).collect()
}

/// Дуга поворота точки `p` вокруг `c` в поле плоскости с рамкой `f` (штрихами)
/// и отметка центра.
fn rot_arc(m: &Mapper, f: &crate::scene::Frame, c: V3, p: V3, deg: f64, st: Stroke) -> Vec<Shape> {
    let n = ((deg.abs() / 4.0).ceil() as usize).clamp(2, 100);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| m.map2(f.epure_of(crate::scene::rotate_point(f, c, p, deg * i as f64 / n as f64))))
        .collect();
    let mut v = vec![tagged(Ln::Construct, pts, st)];
    let q = m.map2(f.epure_of(c));
    v.push(Shape::line_segment([q - Vec2::new(4.0, 0.0), q + Vec2::new(4.0, 0.0)], st));
    v.push(Shape::line_segment([q - Vec2::new(0.0, 4.0), q + Vec2::new(0.0, 4.0)], st));
    v
}

/// Проекции видимых объектов на плоскость `hp` — широкой полупрозрачной обводкой.
/// Конкурирующие точки двух отрезков (по концам) в поле `f`: точки на каждой
/// из прямых, проекции которых совпадают в точке пересечения проекций.
pub fn competing(f: &crate::scene::Frame, l1: (V3, V3), l2: (V3, V3)) -> Option<(V3, V3)> {
    let (a1, b1) = (f.st(l1.0), f.st(l1.1));
    let (a2, b2) = (f.st(l2.0), f.st(l2.1));
    let d1 = (b1.0 - a1.0, b1.1 - a1.1);
    let d2 = (b2.0 - a2.0, b2.1 - a2.1);
    let den = d1.0 * d2.1 - d1.1 * d2.0;
    let scale = (d1.0.hypot(d1.1) * d2.0.hypot(d2.1)).max(1e-12);
    if den.abs() < 1e-9 * scale {
        return None;
    }
    let w = (a2.0 - a1.0, a2.1 - a1.1);
    let s = (w.0 * d2.1 - w.1 * d2.0) / den;
    let t = (w.0 * d1.1 - w.1 * d1.0) / den;
    let tol = 1e-9;
    if !(-tol..=1.0 + tol).contains(&s) || !(-tol..=1.0 + tol).contains(&t) {
        return None;
    }
    Some((l1.0 + (l1.1 - l1.0) * s, l2.0 + (l2.1 - l2.0) * t))
}

/// Ломаная в поле проекций: видимые участки — сплошной, закрытые непрозрачными
/// объектами — штриховой тонкой линией (ГОСТ 2.303).
fn vis_line(shapes: &mut Vec<Shape>, occ: Option<&Occluders>, own: Id, pts: &[V3], map: &dyn Fn(V3) -> Pos2, stroke: Stroke) {
    let Some(occ) = occ else {
        shapes.push(Shape::line(pts.iter().map(|p| map(*p)).collect(), stroke));
        return;
    };
    let thin = Stroke::new((stroke.width * 0.55).max(0.9), stroke.color);
    for (vis, run) in occ.split_polyline(pts, own) {
        let q: Vec<Pos2> = run.iter().map(|p| map(*p)).collect();
        if vis {
            shapes.push(Shape::line(q, stroke));
        } else {
            shapes.push(tagged(Ln::Hidden, q, thin));
        }
    }
}

fn plane_highlight(m: &Mapper, scene: &Scene, geo: &HashMap<Id, Geo>, hp: HlPlane, strong: bool, rect: Rect) -> Vec<Shape> {
    let map = |p: V3| match hp {
        HlPlane::Main(pr) => m.map(pr, p),
        HlPlane::Aux(f) => m.map2(f.epure_of(p)),
    };
    let col = with_alpha(SELECT_COLOR, if strong { 120 } else { 55 });
    let st = Stroke::new(if strong { 7.0 } else { 5.0 }, col);
    let r = if strong { 8.0 } else { 6.5 };
    let mut v = Vec::new();
    for o in scene.objects.iter().filter(|o| o.visible) {
        match geo.get(&o.id) {
            Some(Geo::Point(p)) => v.push(Shape::circle_filled(map(*p), r, col)),
            Some(Geo::Segment(a, b)) => v.push(Shape::line_segment([map(*a), map(*b)], st)),
            Some(Geo::Line(l)) => {
                let k = 1e4 / l.d.len().max(1e-9);
                if let Some((a, b)) = clip_to_rect(map(l.p - l.d * k), map(l.p + l.d * k), rect) {
                    v.push(Shape::line_segment([a, b], st));
                }
            }
            Some(Geo::Plane(_, pts)) if pts.len() >= 2 => {
                let q: Vec<Pos2> = pts.iter().map(|p| map(*p)).collect();
                v.push(Shape::closed_line(q, st));
            }
            Some(g @ (Geo::Curve(..) | Geo::Curves(..))) => {
                for (pts, _) in g.parts().unwrap_or_default() {
                    v.push(Shape::line(pts.iter().map(|p| map(*p)).collect(), st));
                }
            }
            _ => {}
        }
    }
    v
}

/// Точка не лежит ни на одной из координатных осей (хотя бы две координаты ненулевые).
fn off_axes(p: V3) -> bool {
    [p.x, p.y, p.z].iter().filter(|c| c.abs() > 1e-6).count() >= 2
}

/// Характерные точки фигуры (для длины осей).
fn figure_points(geo: &HashMap<Id, Geo>) -> Vec<V3> {
    let mut v = Vec::new();
    for g in geo.values() {
        match g {
            Geo::Point(p) => v.push(*p),
            Geo::Segment(a, b) => v.extend([*a, *b]),
            Geo::Line(l) => v.extend([l.p, l.p + l.d]),
            Geo::Plane(_, pts) | Geo::Curve(pts, _) => v.extend(pts.iter().copied()),
            Geo::Curves(parts) => parts.iter().for_each(|(pts, _)| v.extend(pts.iter().copied())),
            Geo::Poly(pg) => v.extend(pg.verts.iter().copied()),
            Geo::Surface(sg) => {
                for line in sg.boundaries() {
                    v.extend(line);
                }
            }
            _ => {}
        }
    }
    v
}

#[cfg(test)]
mod hatch_tests {
    use super::*;

    /// Штриховка круга: линии под 45°, внутри круга, с заданным шагом.
    #[test]
    fn hatch_circle() {
        let c = Pos2::new(100.0, 100.0);
        let q: Vec<Pos2> = (0..64).map(|k| c + Vec2::angled(k as f32 / 64.0 * std::f32::consts::TAU) * 40.0).collect();
        let edges: Vec<(Pos2, Pos2)> = (0..q.len()).map(|j| (q[j], q[(j + 1) % q.len()])).collect();
        let h = hatch(&edges, 7.0, Pos2::ZERO);
        assert!((10..=13).contains(&h.len()), "{}", h.len());
        for (a, b) in &h {
            assert!(((b.x - a.x) + (b.y - a.y)).abs() < 1e-3, "под 45°");
            assert!((*a - c).length() < 40.5 && (*b - c).length() < 40.5);
        }
        // кольцо (две окружности) — середина не штрихуется
        let inner: Vec<Pos2> = (0..64).map(|k| c + Vec2::angled(k as f32 / 64.0 * std::f32::consts::TAU) * 15.0).collect();
        let mut e2 = edges.clone();
        e2.extend((0..64).map(|j| (inner[j], inner[(j + 1) % 64])));
        let h2 = hatch(&e2, 7.0, Pos2::ZERO);
        assert!(h2.iter().all(|(a, b)| ((*a + (*b - *a) * 0.5) - c).length() > 14.0));
    }
}
