//! Свойства выбранного объекта.

use super::*;

impl DgApp {
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        // выбранное ограничение
        if let Some(cid) = self.selected_c {
            let desc = self
                .scene
                .constraints
                .iter()
                .find(|c| c.id == cid)
                .map(|c| constraints::describe(c, &self.scene));
            let Some(desc) = desc else {
                self.selected_c = None;
                return;
            };
            let err = self
                .scene
                .constraints
                .iter()
                .find(|c| c.id == cid)
                .and_then(|c| constraints::error(c, geo));
            let mut changed = false;
            let mut delete = false;
            let c = self.scene.constraints.iter_mut().find(|c| c.id == cid).unwrap();
            ui.label(RichText::new(desc).strong());
            ui.label(format!("Поле эпюра: {}", c.proj.name()));
            match err {
                Some(e) if e <= constraints::SATISFIED => {
                    ui.colored_label(OK_COLOR, "выполнено");
                }
                Some(e) => {
                    ui.colored_label(red(), format!("не выполнено (невязка {})", fmt(e)));
                }
                None => {
                    ui.colored_label(red(), "геометрия не определена");
                }
            }
            let angle = c.kind.is_angle();
            let mut new_value = None;
            let mut toggle = false;
            if let Some(v) = c.kind.value() {
                ui.horizontal(|ui| {
                    ui.label("Значение");
                    let mut x = v;
                    let mut dv = egui::DragValue::new(&mut x).speed(0.25).range(0.0..=f64::INFINITY);
                    if angle {
                        dv = dv.suffix("°").range(0.0..=180.0);
                    }
                    if reg(&mut self.form.fields, true, ui.add(dv)).changed() {
                        new_value = Some(x);
                    }
                });
            }
            ui.horizontal(|ui| {
                let mut en = c.enabled;
                toggle = ui.checkbox(&mut en, "Включено").changed();
                if ui.button(crate::i18n::tr("Удалить")).clicked() {
                    delete = true;
                }
            });
            if let Some(v) = new_value {
                self.set_dim_value(cid, v);
            }
            if toggle {
                self.toggle_constraint(cid);
            }
            if delete {
                self.scene.constraints.retain(|c| c.id != cid);
                self.selected_c = None;
                changed = true;
            }
            if changed {
                self.dirty = true;
            }
            return;
        }

        let Some(id) = self.single() else { return };
        let Some(obj) = self.scene.get(id) else { return };
        let desc = self.scene.describe(&obj.def);
        let deps = self.scene.dependents(id).len() - 1;
        // выравнивание оси доп. плоскости: (имя прямой, ⊥?, вычисленная 2-я точка оси)
        let align_info = match (&obj.def, geo.get(&id)) {
            (Def::AuxProj { align: Some(al), p, q, .. }, Some(Geo::Aux(ag))) => {
                let len = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt().max(1.0);
                let o3 = ag.frame.o3;
                let q3 = o3 + ag.frame.eu * len;
                let (a, b) = (ag.base_frame.st(o3), ag.base_frame.st(q3));
                let name = align_name(&self.scene, al, None);
                Some((name, al.perp, [a.0, a.1], [b.0, b.1]))
            }
            _ => None,
        };
        // угол поворота, заданный ограничениями на повёрнутые объекты
        let rot_driven: Vec<String> = match obj.def {
            Def::PointRot { c, plane, angle, .. } => {
                let mut dep: HashSet<Id> = HashSet::new();
                for o in &self.scene.objects {
                    if let Def::PointRot { c: c2, plane: p2, angle: a2, .. } = o.def
                        && c2 == c
                        && p2 == plane
                        && (a2 - angle).abs() < 1e-9
                    {
                        dep.extend(self.scene.dependents(o.id));
                    }
                }
                self.scene
                    .constraints
                    .iter()
                    .filter(|k| k.enabled && k.kind.refs().iter().any(|r| dep.contains(r)))
                    .map(|k| constraints::describe(k, &self.scene))
                    .collect()
            }
            _ => Vec::new(),
        };
        // линия пересечения: построение способом посредников и имена поверхностей
        let inter = match obj.def {
            Def::SurfInter { a, b, method, .. } if method != crate::scene::InterMethod::None => {
                crate::mediators::for_object(&self.scene, geo, id).map(|r| (r, o_name(&self.scene, a), o_name(&self.scene, b)))
            }
            _ => None,
        };
        let mut inter_text: Option<(String, Option<String>)> = None;
        let o = self.scene.get_mut(id).unwrap();
        let mut changed = false;
        // угол повёрнутой точки: (старый, новый) — меняется у всех точек того же поворота
        let mut rot_edit: Option<(f64, f64)> = None;
        let mut align_edit: Option<(bool, f64)> = None;
        let mut true_shape: Option<Proj> = None;
        let mut to_traces: Option<(f64, f64, f64)> = None;
        // перемещение: (старые, новые) угол и сдвиг — меняются у всех точек этого перемещения
        type MoveParams = (f64, (f64, f64));
        let mut move_edit: Option<(MoveParams, MoveParams)> = None;
        egui::Grid::new("props").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(crate::i18n::tr("Имя"));
            reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(150.0)));
            ui.end_row();
            ui.label("Цвет");
            ui.color_edit_button_srgb(&mut o.color);
            ui.end_row();
            if o.def.kind() != Kind::Epure {
                ui.label("Только на эпюре");
                ui.checkbox(&mut o.hide3d, "")
                    .on_hover_text("Не показывать объект в 3D — например, вспомогательные построения");
                ui.end_row();
            }
            ui.label("Задание");
            ui.label(desc);
            ui.end_row();
            match &mut o.def {
                Def::Point { p } => {
                    for (lbl, v) in [("x", &mut p.x), ("y", &mut p.y), ("z", &mut p.z)] {
                        ui.label(lbl);
                        changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(v).speed(0.5))).changed();
                        ui.end_row();
                    }
                }
                Def::TrueLen { seg, field, flip } => {
                    if let (Some(Geo::Segment(a, b)), Some(f)) = (geo.get(seg), field.frame(geo)) {
                        let t = true_len_tri(&f, *a, *b, *flip);
                        ui.label("Натур. величина");
                        ui.label(RichText::new(fmt(t.len)).strong());
                        ui.end_row();
                        ui.label("Разность расстояний Δ");
                        ui.label(fmt(t.delta.abs()));
                        ui.end_row();
                        ui.label("Угол наклона");
                        ui.label(format!("{}°", fmt(t.angle)));
                        ui.end_row();
                    }
                    ui.label("На другую сторону");
                    changed |= ui.checkbox(flip, "").changed();
                    ui.end_row();
                }
                Def::SurfSection { .. } => {
                    ui.label("Натур. величина");
                    ui.horizontal(|ui| {
                        for pr in [Proj::H, Proj::V, Proj::W] {
                            if ui
                                .small_button(format!("→ {}", pr.name()))
                                .on_hover_text(format!(
                                    "Совместить плоскость сечения с {} вокруг её следа — сечение в натуральную величину",
                                    pr.name()
                                ))
                                .clicked()
                            {
                                true_shape = Some(pr);
                            }
                        }
                    });
                    ui.end_row();
                }
                Def::SurfInter { method, meds, step, .. } => {
                    use crate::mediators::{describe_monge, describe_step, method_title, METHODS};
                    use crate::scene::InterMethod;
                    ui.label(crate::i18n::tr("Построение"));
                    let r = egui::ComboBox::from_id_salt("inter_method")
                        .selected_text(method_title(*method))
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for m in METHODS {
                                changed |= ui.selectable_value(method, m, method_title(m)).changed();
                            }
                        })
                        .response
                        .on_hover_text("Способ посредников, которым строится линия пересечения");
                    underline(&r);
                    ui.end_row();
                    match inter.as_ref().map(|(r, na, nb)| (r.as_ref(), na, nb)) {
                        Some((Ok(bd), na, nb)) => {
                            if *method == InterMethod::Auto {
                                ui.label("Выбран способ");
                                ui.label(method_title(bd.method));
                                ui.end_row();
                            }
                            ui.label("Промежуточных посредников");
                            changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(meds).range(1..=24)))
                                .on_hover_text("Опорные посредники — через крайние точки линии — добавляются к ним")
                                .changed();
                            ui.end_row();
                            let n = bd.steps.len();
                            let cur = if *step > n { 0 } else { *step };
                            ui.label("Шаг");
                            ui.horizontal(|ui| {
                                if ui.add_enabled(cur != 1 && n > 0, egui::Button::new("◀")).on_hover_text("Предыдущий шаг").clicked() {
                                    *step = (if cur == 0 { n } else { cur }).saturating_sub(1).max(1);
                                    changed = true;
                                }
                                ui.label(if cur == 0 { format!("все ({n})") } else { format!("{cur} из {n}") });
                                if ui.add_enabled(n > 0, egui::Button::new("▶")).on_hover_text("Следующий шаг").clicked() {
                                    *step = if cur == 0 { 1 } else if cur >= n { 0 } else { cur + 1 };
                                    changed = true;
                                }
                                if ui.add_enabled(cur != 0, egui::Button::new("Все")).clicked() {
                                    *step = 0;
                                    changed = true;
                                }
                            });
                            ui.end_row();
                            let text = if cur == 0 {
                                let pts: usize = bd.steps.iter().map(|s| s.pts.len()).sum();
                                let keys = bd.steps.iter().filter(|s| s.key).count();
                                format!(
                                    "{} ∩ {}: {} посредников ({keys} опорных), {pts} точек линии пересечения. \
                                     Каждый посредник рассекает обе поверхности по простым линиям; \
                                     их общие точки принадлежат искомой линии. ▶ — по шагам.",
                                    na, nb, n
                                )
                            } else {
                                format!("Шаг {cur}. {}", describe_step(bd, cur - 1))
                            };
                            let note = [bd.note.clone(), bd.monge.as_ref().map(describe_monge)].into_iter().flatten().collect::<Vec<_>>();
                            inter_text = Some((text, (!note.is_empty()).then(|| note.join("\n"))));
                        }
                        Some((Err(e), _, _)) => {
                            ui.label("Способ");
                            ui.colored_label(red(), e);
                            ui.end_row();
                        }
                        None => {}
                    }
                }
                Def::Unfold { at, .. } => {
                    ui.label("Место на эпюре");
                    ui.horizontal(|ui| {
                        let [ax, ay] = at;
                        for (v, p) in [(ax, "← "), (ay, "↓ ")] {
                            let r = ui.add(egui::DragValue::new(v).speed(1.0).prefix(p));
                            underline(&r);
                            changed |= r.changed();
                        }
                    });
                    ui.end_row();
                }
                Def::SectionTrue { flip, .. } => {
                    ui.label("На другую сторону");
                    changed |= ui.checkbox(flip, "").changed();
                    ui.end_row();
                }
                Def::PointSurf { back, proj, .. } => {
                    ui.label("Задана проекция");
                    ui.label(proj.name());
                    ui.end_row();
                    ui.label("Невидимая (дальняя)");
                    changed |= ui.checkbox(back, "").changed();
                    ui.end_row();
                }
                Def::Dim { off, text, .. } => {
                    ui.label("Текст (пусто — длина)");
                    changed |= reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(text).desired_width(150.0))).changed();
                    ui.end_row();
                    ui.label("Относ размерной линии");
                    changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(off).speed(0.5))).changed();
                    ui.end_row();
                }
                Def::Note { text, .. } => {
                    ui.label("Текст");
                    changed |= reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(text).desired_width(150.0))).changed();
                    ui.end_row();
                }
                Def::EpLine { dashed, ext, .. } => {
                    ui.label("Штриховая");
                    changed |= ui.checkbox(dashed, "").changed();
                    ui.end_row();
                    ui.label("Продолжить (прямая)");
                    changed |= ui.checkbox(ext, "").changed();
                    ui.end_row();
                }
                Def::PointAlign { flip, frac, .. } => {
                    let old = (*flip, *frac);
                    ui.label(crate::i18n::tr("Положение"));
                    let mut pct = *frac * 100.0;
                    if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %")).changed() {
                        *frac = pct / 100.0;
                    }
                    ui.end_row();
                    ui.label("Другая сторона");
                    ui.checkbox(flip, "");
                    ui.end_row();
                    if old != (*flip, *frac) {
                        changed = true;
                        align_edit = Some((*flip, *frac));
                    }
                }
                Def::PointRot { angle, .. } if !rot_driven.is_empty() => {
                    ui.label(crate::i18n::tr("Угол, °"));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(fmt(*angle)).strong());
                        ui.label(
                            RichText::new(format!("подбирается по ограничениям: {}", rot_driven.join("; ")))
                                .small()
                                .weak(),
                        );
                    });
                    ui.end_row();
                }
                Def::PointRot { angle, .. } => {
                    ui.label(crate::i18n::tr("Угол, °"));
                    let old = *angle;
                    if reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(angle).speed(1.0).range(-360.0..=360.0))).changed() {
                        changed = true;
                        rot_edit = Some((old, *angle));
                    }
                    ui.end_row();
                }
                Def::PointMove { angle, shift, .. } => {
                    let old = (*angle, *shift);
                    ui.label("Поворот, °");
                    let mut ch = reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(angle).speed(1.0).range(-360.0..=360.0))).changed();
                    ui.end_row();
                    ui.label("Сдвиг на эпюре →, ↓");
                    ui.horizontal(|ui| {
                        ch |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut shift.0).speed(0.5))).changed();
                        ch |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut shift.1).speed(0.5))).changed();
                    });
                    ui.end_row();
                    if ch {
                        changed = true;
                        move_edit = Some((old, (*angle, *shift)));
                    }
                }
                Def::PlaneTraces { x, ah, af } => {
                    ui.label("x точки схода X");
                    changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(x).speed(0.5))).changed();
                    ui.end_row();
                    ui.label("Угол h₀ / f₀ с осью x, °");
                    ui.horizontal(|ui| {
                        for v in [ah, af] {
                            changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(v).speed(1.0).range(-180.0..=180.0))).changed();
                        }
                    });
                    ui.end_row();
                }
                Def::PlaneLine { kind, .. } => {
                    ui.label("Линия");
                    let old = *kind;
                    underline(&egui::ComboBox::from_id_salt("prop_plane_line")
                        .width(220.0)
                        .selected_text(kind.title())
                        .show_ui(ui, |ui| {
                            for m in PlaneLineKind::ALL {
                                ui.selectable_value(kind, m, m.title());
                            }
                        }).response);
                    changed |= *kind != old;
                    ui.end_row();
                }
                Def::PlaneLevel { value, .. } => {
                    ui.label("c");
                    changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(value).speed(0.5))).changed();
                    ui.end_row();
                }
                Def::Circle { r, .. } | Def::Sphere { r, .. } => {
                    ui.label("Радиус R");
                    changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(r).speed(0.5).range(0.1..=1000.0))).changed();
                    ui.end_row();
                }
                Def::Ellipsoid { rx, ry, rz, .. } => {
                    ui.label("Полуоси x / y / z");
                    ui.horizontal(|ui| {
                        for v in [rx, ry, rz] {
                            changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(v).speed(0.5).range(0.1..=1000.0))).changed();
                        }
                    });
                    ui.end_row();
                }
                Def::ArcC { big, .. } => {
                    ui.label("Большая дуга");
                    changed |= ui.checkbox(big, "").changed();
                    ui.end_row();
                }
                Def::Torus { big, small, .. } => {
                    ui.label("R / r");
                    ui.horizontal(|ui| {
                        changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(big).speed(0.5).range(0.1..=1000.0))).changed();
                        changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(small).speed(0.25).range(0.1..=1000.0))).changed();
                    });
                    ui.end_row();
                }
                Def::AuxProj { base, parent, p, q, side, align } => {
                    if let Some((lname, perp, fp, fq)) = &align_info {
                        ui.label(crate::i18n::tr("Ось"));
                        ui.horizontal(|ui| {
                            ui.label(format!("{} проекции {lname}", if *perp { "⊥" } else { "∥" }));
                            if ui.small_button("Снять").on_hover_text("Оставить ось в текущем положении").clicked() {
                                *align = None;
                                *p = *fp;
                                *q = *fq;
                                changed = true;
                            }
                        });
                        ui.end_row();
                    }
                    // координаты в поле базовой плоскости
                    let (cu, cv) = match (parent, base) {
                        (Some(_), _) => ("s", "t"),
                        (None, Proj::H) => ("x", "y"),
                        (None, Proj::V) => ("x", "z"),
                        (None, Proj::W) => ("y", "z"),
                    };
                    for (lbl, pt) in [("Точка оси 1", p), ("Точка оси 2", q)] {
                        ui.label(lbl);
                        ui.horizontal(|ui| {
                            ui.label(cu);
                            changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut pt[0]).speed(0.5))).changed();
                            ui.label(cv);
                            changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut pt[1]).speed(0.5))).changed();
                        });
                        ui.end_row();
                    }
                    ui.label("Сторона");
                    if ui.button("⇄ на другую сторону оси").clicked() {
                        *side = -*side;
                        changed = true;
                    }
                    ui.end_row();
                }
                Def::Spline { closed, .. } => {
                    ui.label("Замкнутая");
                    changed |= ui.checkbox(closed, "").changed();
                    ui.end_row();
                }
                Def::CurveEq { x, y, z, t0, t1, .. } => {
                    for (c, f) in [("x(t) =", x), ("y(t) =", y), ("z(t) =", z)] {
                        ui.label(c);
                        changed |= reg(
                            &mut self.form.fields,
                            false,
                            ui.add(egui::TextEdit::singleline(f).desired_width(170.0).code_editor()),
                        )
                        .changed();
                        ui.end_row();
                    }
                    ui.label(crate::i18n::tr("t от … до"));
                    ui.horizontal(|ui| {
                        changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(t0).speed(0.05))).changed();
                        changed |= reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(t1).speed(0.05))).changed();
                    });
                    ui.end_row();
                }
                _ => {}
            }
            match geo.get(&id) {
                Some(Geo::Point(p)) if !matches!(o.def, Def::Point { .. }) => {
                    ui.label("Координаты");
                    ui.label(format!("({}; {}; {})", fmt(p.x), fmt(p.y), fmt(p.z)));
                    ui.end_row();
                }
                Some(Geo::Curve(pts, closed)) => {
                    let len = crate::sections::poly_len(pts, *closed);
                    ui.label("Длина");
                    ui.label(format!("≈ {}{}", fmt(len), if *closed { " (замкнутая)" } else { "" }));
                    ui.end_row();
                }
                Some(Geo::Sheet(sh)) => {
                    ui.label("Площадь");
                    ui.label(format!("≈ {}", fmt(sh.area())));
                    ui.end_row();
                }
                Some(Geo::Poly(pg)) => {
                    let area: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() / 2.0).sum();
                    ui.label("Площадь поверхности");
                    ui.label(format!("≈ {}", fmt(area)));
                    ui.end_row();
                }
                Some(Geo::Curves(parts)) => {
                    let len: f64 = parts.iter().map(|(p, c)| crate::sections::poly_len(p, *c)).sum();
                    ui.label("Длина");
                    ui.label(format!("≈ {}", fmt(len)));
                    ui.end_row();
                    ui.label("Частей");
                    let closed = parts.iter().filter(|p| p.1).count();
                    ui.label(format!("{} (замкнутых {closed})", parts.len()));
                    ui.end_row();
                }
                Some(Geo::Segment(a, b)) => {
                    let d = *b - *a;
                    ui.label("Натур. величина");
                    ui.label(fmt(d.len()));
                    ui.end_row();
                    ui.label("Проекции");
                    ui.label(format!(
                        "|π₁| = {}, |π₂| = {}",
                        fmt(d.x.hypot(d.y)),
                        fmt(d.x.hypot(d.z))
                    ));
                    ui.end_row();
                    ui.label("Наклон к π₁, π₂");
                    let dn = d.normalized();
                    ui.label(format!(
                        "{}°, {}°",
                        fmt(dn.z.abs().asin().to_degrees()),
                        fmt(dn.y.abs().asin().to_degrees())
                    ));
                    ui.end_row();
                }
                Some(Geo::Plane(pl, _)) => {
                    ui.label("Уравнение");
                    ui.label(plane_equation(pl));
                    ui.end_row();
                    // угол плоскости с плоскостью проекций = углу её линии наибольшего наклона
                    let ang = |e: V3| fmt(pl.n.normalized().dot(e).abs().clamp(0.0, 1.0).acos().to_degrees());
                    ui.label("Угол с π₁, π₂, π₃");
                    ui.label(format!("{}°, {}°, {}°", ang(V3::Z), ang(V3::Y), ang(V3::X)));
                    ui.end_row();
                    if !matches!(o.def, Def::PlaneTraces { .. }) {
                        ui.label("Следы");
                        match crate::scene::plane_to_traces(*pl) {
                            Some(t) => {
                                if ui
                                    .small_button("задать плоскость следами")
                                    .on_hover_text("Построить ту же плоскость, заданную следами h₀, f₀ и точкой схода X")
                                    .clicked()
                                {
                                    to_traces = Some(t);
                                }
                            }
                            None => {
                                ui.label(RichText::new("плоскость ∥ оси x — точки схода нет").weak());
                            }
                        }
                        ui.end_row();
                    }
                }
                Some(Geo::Line(l)) => {
                    let dn = l.d.normalized();
                    ui.label("Наклон к π₁, π₂");
                    ui.label(format!(
                        "{}°, {}°",
                        fmt(dn.z.abs().asin().to_degrees()),
                        fmt(dn.y.abs().asin().to_degrees())
                    ));
                    ui.end_row();
                }
                Some(Geo::Invalid(e)) => {
                    ui.label("Ошибка");
                    ui.colored_label(red(), e);
                    ui.end_row();
                }
                _ => {}
            }
        });
        if let Some(note) = self.scene.get(id).map(|o| o.note.clone()).filter(|n| !n.trim().is_empty()) {
            ui.add_space(4.0);
            ui.label(RichText::new(note).italics());
        }
        if let Some((text, note)) = inter_text {
            ui.add_space(4.0);
            ui.label(text);
            if let Some(n) = note {
                ui.label(RichText::new(n).small().weak());
            }
            ui.add_space(4.0);
        }
        if let Some((x, ah, af)) = to_traces {
            let name = self.scene.suggest_name(Kind::Plane);
            self.scene.add(name.clone(), Def::PlaneTraces { x, ah, af });
            self.form.message = Some((true, format!("Плоскость {name} задана следами: X = {}, h₀ — {}°, f₀ — {}°", fmt(x), fmt(ah), fmt(af))));
            self.dirty = true;
        }
        if let Some(onto) = true_shape {
            let name = format!("{}₀", o_name(&self.scene, id));
            let nid = self.scene.add(name, Def::SectionTrue { sect: id, onto, flip: false });
            if let Some(o) = self.scene.get_mut(nid) {
                o.color = [214, 120, 30];
            }
            self.form.message = Some((true, format!("Натуральная величина сечения — совмещение с {}", onto.name())));
            self.dirty = true;
        }
        // положение и сторона совмещения — сразу у всех точек этого совмещения
        if let Some((nf, nr)) = align_edit
            && let Some(Def::PointAlign { plane, onto, level, back, .. }) = self.scene.get(id).map(|o| o.def.clone())
        {
            for o in &mut self.scene.objects {
                if let Def::PointAlign { plane: p2, onto: o2, level: l2, back: b2, flip, frac, .. } = &mut o.def
                    && (*p2, *o2, *l2, *b2) == (plane, onto, level, back)
                {
                    *flip = nf;
                    *frac = nr;
                }
            }
        }
        if let Some((old, new)) = move_edit
            && let Some(Def::PointMove { c, plane, .. }) = self.scene.get(id).map(|o| o.def.clone())
        {
            for o in &mut self.scene.objects {
                if let Def::PointMove { c: c2, plane: p2, angle, shift, .. } = &mut o.def
                    && *c2 == c
                    && *p2 == plane
                    && (*angle, *shift) == old
                {
                    (*angle, *shift) = new;
                }
            }
        }
        if let Some((old, new)) = rot_edit
            && let Some(Def::PointRot { c, plane, .. }) = self.scene.get(id).map(|o| o.def.clone())
        {
            for o in &mut self.scene.objects {
                if let Def::PointRot { c: c2, plane: p2, angle, .. } = &mut o.def
                    && *c2 == c
                    && *p2 == plane
                    && (*angle - old).abs() < 1e-9
                {
                    *angle = new;
                }
            }
        }
        if changed {
            self.dirty = true;
            self.lock = Some((id, [true; 3]));
        }
        ui.horizontal(|ui| {
            let lbl = if deps > 0 { format!("Удалить (+{deps} зависимых)") } else { "Удалить".into() };
            if ui.button(lbl).clicked() {
                self.delete_object(id);
            }
            if matches!(self.scene.get(id).map(|o| &o.def), Some(Def::Point { .. }))
                && !self.scene.constraints.iter().any(|c| c.kind == CKind::Fix { p: id })
                && ui.button("Закрепить").clicked()
            {
                self.scene.add_constraint(CKind::Fix { p: id }, Proj::V);
            }
        });
    }
}
