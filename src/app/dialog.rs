//! Плавающий диалог операции: параметры построения.

use super::*;

impl DgApp {
    pub(super) fn dialog(&mut self, ctx: &egui::Context, anchor: egui::Pos2, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        // ограничения (как в скетчере Onshape) и анализ работают без диалога
        if tool.dialogless() {
            return;
        }
        let (title, icon) = if tool != Tool::Select {
            (tool.title().to_string(), Some(tool.icon()))
        } else if let Some(c) = self.selected_c.and_then(|id| self.scene.constraints.iter().find(|c| c.id == id)) {
            ("Ограничение".to_string(), Some(constraint_icon(&c.kind)))
        } else if let Some(o) = self.single().and_then(|id| self.scene.get(id)) {
            (o.name.clone(), Some(kind_icon(&o.def)))
        } else {
            return;
        };
        let mut ok = false;
        let mut cancel = false;
        // клавиатура: Enter / ↓ — следующее поле, ↑ — предыдущее, Enter на последнем — завершить
        let prev = std::mem::take(&mut self.form.fields);
        let cur = ctx.memory(|m| m.focused()).and_then(|f| prev.iter().position(|x| x.0 == f));
        let mut go: Option<usize> = None;
        let mut enter_last = false;
        if let Some(i) = cur {
            let (down, up) = ctx.input_mut(|inp| {
                (inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
            });
            let enter = ctx.input(|inp| inp.key_pressed(egui::Key::Enter));
            if down || enter {
                if i + 1 < prev.len() {
                    go = Some(i + 1);
                    // Enter не должен дойти до следующего поля (оно сразу потеряло бы фокус)
                    ctx.input_mut(|inp| inp.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                } else if enter {
                    enter_last = true;
                }
            }
            if up {
                go = Some(i.saturating_sub(1));
            }
        }
        // фокус переносится до отрисовки полей: старое поле применит введённый текст,
        // новое — выделит своё значение целиком (ввод сразу заменяет его)
        if std::mem::take(&mut self.form.refocus) {
            go = prev.iter().position(|f| f.1).or((!prev.is_empty()).then_some(0));
        }
        if let Some(j) = go.filter(|j| *j < prev.len()) {
            let id = prev[j].0;
            ctx.memory_mut(|m| m.request_focus(id));
        }
        egui::Window::new(RichText::new(&title).strong())
            .id(egui::Id::unique("op_dialog"))
            .default_pos(anchor)
            .resizable(false)
            .collapsible(true)
            .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(8)).corner_radius(6.0))
            .show(ctx, |ui| {
                ui.set_width(280.0);
                // поля ввода и кнопки без заливки
                let v = ui.visuals_mut();
                v.text_edit_bg_color = Some(Color32::TRANSPARENT);
                // рамок нет: у полей — только нижняя линия (см. `underline`)
                // (толщина 0 — рамки нет, а цвет остаётся цветом выделенного текста)
                v.selection.stroke.width = 0.0;
                let w = &mut v.widgets;
                for (st, box_fill) in
                    [(&mut w.inactive, gray(225)), (&mut w.hovered, gray(205)), (&mut w.active, gray(190)), (&mut w.open, gray(205))]
                {
                    // bg_fill — только квадратик флажка и кружок переключателя
                    st.bg_fill = box_fill;
                    st.weak_bg_fill = Color32::TRANSPARENT;
                    st.bg_stroke = egui::Stroke::NONE;
                    st.expansion = 0.0;
                }
                ui.horizontal(|ui| {
                    if let Some(i) = icon {
                        icons::small_mono(ui, i);
                    }
                    ui.label(
                        RichText::new(if tool == Tool::Select {
                            crate::i18n::tr("Свойства")
                        } else {
                            crate::i18n::tr("Построение")
                        })
                        .weak(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icons::glyph_button(ui, "✖", "Отмена (Esc)").clicked() {
                            cancel = true;
                        }
                        if tool != Tool::Select && icons::glyph_button(ui, "✔", "Применить (Enter)").clicked() {
                            ok = true;
                        }
                    });
                });
                ui.separator();
                if tool == Tool::Select {
                    self.properties(ui, geo);
                } else {
                    self.tool_params(ui);
                }
                if let Some((good, msg)) = &self.form.message {
                    ui.add_space(4.0);
                    ui.colored_label(if *good { OK_COLOR } else { red() }, msg);
                }
            });
        if enter_last && tool != Tool::Select {
            ok = true;
        }
        // новый диалог построения — сразу ввод в первое (числовое, если есть) поле
        let key = (tool, self.single(), self.selected_c);
        if self.form.dlg_key != Some(key) {
            self.form.dlg_key = Some(key);
            if tool != Tool::Select {
                self.form.refocus = true;
                ctx.request_repaint();
            }
        }
        if ok {
            self.create_object();
            // следующая точка/объект — снова с первого поля
            self.form.refocus = true;
            ctx.request_repaint();
        }
        if cancel {
            if tool == Tool::Select {
                self.sel.clear();
                self.selected_c = None;
            } else if self.form.busy() {
                self.form.reset_input();
            } else {
                self.set_tool(Tool::Select);
            }
        }
    }

    pub(super) fn selection_box(&mut self, ui: &mut egui::Ui, label: &str, idx: usize) {
        ui.label(label);
        let txt = self.form.slots.get(idx).and_then(|id| self.scene.get(*id)).map(|o| o.name.clone());
        let filled = txt.is_some();
        let active = idx == self.form.slots.len();
        // без заливки и рамки — нижняя линия; у ожидающего выбора поля она синяя
        let accent = themed(Color32::from_rgb(33, 118, 220), Color32::from_rgb(110, 170, 240));
        let resp = egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(2, 2))
            .show(ui, |ui| {
                ui.set_min_width(150.0);
                match txt {
                    Some(t) => ui.label(RichText::new(t).strong()),
                    None if active => ui.label(RichText::new("выберите…").color(accent)),
                    None => ui.label(RichText::new("—").weak()),
                };
            })
            .response;
        let (w, c) = if active && !filled { (1.5, accent) } else { (1.0, gray(190)) };
        ui.painter().hline(resp.rect.x_range(), resp.rect.bottom() - 0.5, egui::Stroke::new(w, c));
        if filled && resp.interact(egui::Sense::click()).on_hover_text(crate::i18n::tr("Щёлкните, чтобы очистить")).clicked()
        {
            if (matches!(self.form.tool, Tool::Rotate | Tool::Move | Tool::Sweep) && idx >= 2)
                || self.form.tool == Tool::Loft
                || (self.form.tool == Tool::Align && idx >= self.form.slot_spec().len())
            {
                self.form.slots.remove(idx); // дополнительный объект / сечение
            } else {
                self.form.slots.truncate(idx);
            }
        }
        ui.end_row();
    }

    pub(super) fn tool_params(&mut self, ui: &mut egui::Ui) {
        let tool = self.form.tool;
        let before = (
            self.form.plane_mode,
            self.form.circle_mode,
            self.form.ruled_mode,
            self.form.surf_mode,
            self.form.arc_mode,
            self.form.through_mode,
        );
        match tool {
            Tool::Plane => {
                underline(
                    &egui::ComboBox::from_id_salt("dlg_plane_mode")
                        .width(260.0)
                        .selected_text(self.form.plane_mode.title())
                        .show_ui(ui, |ui| {
                            for m in PlaneMode::ALL {
                                if m != PlaneMode::ThreePoints {
                                    ui.selectable_value(&mut self.form.plane_mode, m, m.title());
                                }
                            }
                        })
                        .response,
                );
            }
            Tool::Circle => {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.form.circle_mode, CircleMode::Level, "уровня (центр, R)");
                    ui.selectable_value(&mut self.form.circle_mode, CircleMode::ThreePoints, "через 3 точки");
                    ui.selectable_value(&mut self.form.circle_mode, CircleMode::CenterPoint, "центр, точка, плоскость");
                });
            }
            Tool::Arc => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.form.arc_mode, ArcMode::ThreePoints, "через 3 точки");
                    ui.selectable_value(&mut self.form.arc_mode, ArcMode::Center, "центр, начало, конец");
                });
                if self.form.arc_mode == ArcMode::Center {
                    ui.checkbox(&mut self.form.arc_big, "большая дуга (> 180°)");
                }
            }
            Tool::Ruled => {
                underline(
                    &egui::ComboBox::from_id_salt("dlg_ruled_mode")
                        .width(260.0)
                        .selected_text(self.form.ruled_mode.title())
                        .show_ui(ui, |ui| {
                            for m in RuledMode::ALL {
                                ui.selectable_value(&mut self.form.ruled_mode, m, m.title());
                            }
                        })
                        .response,
                );
            }
            Tool::Through => {
                underline(
                    &egui::ComboBox::from_id_salt("dlg_through_mode")
                        .width(260.0)
                        .selected_text(self.form.through_mode.title())
                        .show_ui(ui, |ui| {
                            for m in ThroughMode::ALL {
                                ui.selectable_value(&mut self.form.through_mode, m, m.title());
                            }
                        })
                        .response,
                );
            }
            Tool::PlaneLines => {
                let k = self.form.plane_line.get_or_insert(PlaneLineKind::H);
                ui.vertical(|ui| {
                    for m in PlaneLineKind::ALL {
                        ui.radio_value(k, m, m.title());
                    }
                });
            }
            Tool::Tangent => {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.form.tangent_normal, false, "касательная плоскость");
                    ui.selectable_value(&mut self.form.tangent_normal, true, "нормаль");
                });
            }
            Tool::NonRuled => {
                underline(
                    &egui::ComboBox::from_id_salt("dlg_surf_mode")
                        .width(260.0)
                        .selected_text(self.form.surf_mode.title())
                        .show_ui(ui, |ui| {
                            for m in SurfMode::ALL {
                                ui.selectable_value(&mut self.form.surf_mode, m, m.title());
                            }
                        })
                        .response,
                );
            }
            _ => {}
        }
        if self.form.tool == Tool::Plane && self.form.plane_mode == PlaneMode::ThreePoints {
            self.form.plane_mode = PlaneMode::PointLine;
        }
        if before
            != (
                self.form.plane_mode,
                self.form.circle_mode,
                self.form.ruled_mode,
                self.form.surf_mode,
                self.form.arc_mode,
                self.form.through_mode,
            )
        {
            self.form.reset_input();
        }
        if tool == Tool::AuxPlane {
            let cur = self.cur_plane();
            let mut pick = cur;
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Новая плоскость ⊥"));
                underline(
                    &egui::ComboBox::from_id_salt("dlg_aux_base")
                        .width(150.0)
                        .selected_text(match cur {
                            PlaneRef::Main(_) => "π₁ / π₂ / π₃ (по полю щелчка)".to_string(),
                            PlaneRef::Aux(_) => self.plane_name(cur),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut pick, PlaneRef::Main(self.form.cur_main), "π₁ / π₂ / π₃ (по полю щелчка)");
                            for p in self.planes().into_iter().filter(|p| matches!(p, PlaneRef::Aux(_))) {
                                ui.selectable_value(&mut pick, p, self.plane_name(p));
                            }
                        })
                        .response,
                );
            });
            if pick != cur {
                self.set_cur_plane(pick);
            }
        }
        if tool == Tool::PointSurf {
            ui.checkbox(&mut self.form.surf_back, "невидимая точка (дальняя от наблюдателя)")
                .on_hover_text(crate::i18n::tr("Одной проекции соответствуют две точки поверхности: ближняя (видимая) и дальняя"));
        }
        if tool == Tool::Annot {
            let before = self.form.annot_mode;
            ui.horizontal(|ui| {
                for m in AnnotMode::ALL {
                    ui.selectable_value(&mut self.form.annot_mode, m, m.title());
                }
            });
            if before != self.form.annot_mode {
                self.form.reset_input();
            }
            ui.horizontal(|ui| {
                ui.label(if self.form.annot_mode == AnnotMode::Dim { "Текст (пусто — длина)" } else { "Текст" });
                reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(&mut self.form.annot_text).desired_width(170.0)));
            });
            if self.form.annot_mode == AnnotMode::Dim {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Знаки:").weak());
                    for sym in ["Ø", "R", "□", "∠", "°", "±", "×"] {
                        if ui.small_button(sym).clicked() {
                            self.form.annot_text.push_str(sym);
                        }
                    }
                });
            }
        }
        if tool == Tool::EpLine {
            ui.checkbox(&mut self.form.ep_dashed, "штриховая");
            ui.checkbox(&mut self.form.ep_ext, "прямая — продолжить в обе стороны");
        }
        if tool == Tool::Align {
            let before = (self.form.align_level, self.form.align_onto);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Совместить с"));
                for pr in [Proj::H, Proj::V, Proj::W] {
                    ui.selectable_value(&mut self.form.align_onto, pr, pr.name());
                }
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Ось"));
                let lvl = match self.form.align_onto {
                    Proj::H => "горизонталь через точку",
                    Proj::V => "фронталь через точку",
                    Proj::W => "профильная прямая через точку",
                };
                ui.selectable_value(&mut self.form.align_level, false, "след плоскости");
                ui.selectable_value(&mut self.form.align_level, true, lvl);
            });
            if before.0 != self.form.align_level {
                self.form.reset_input();
            }
            ui.checkbox(&mut self.form.align_flip, "повернуть в другую сторону");
            ui.checkbox(&mut self.form.align_back, "обратно: из совмещённого положения на плоскость").on_hover_text(
                "Точки, построенные в совмещённой плоскости (например, правильный многоугольник), \
                                возвращаются на исходную плоскость",
            );
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Положение"));
                let mut pct = self.form.align_frac * 100.0;
                if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %")).changed() {
                    self.form.align_frac = pct / 100.0;
                }
            });
        }
        if matches!(tool, Tool::Rotate | Tool::Move) {
            let cur = self.rot_plane();
            let mut pick = cur;
            let align = self.rot_align_angle();
            ui.horizontal(|ui| {
                ui.label(if tool == Tool::Move { "Перемещение ∥" } else { "Ось вращения ⊥" });
                underline(
                    &egui::ComboBox::from_id_salt("dlg_rot_plane")
                        .width(120.0)
                        .selected_text(self.plane_name(cur))
                        .show_ui(ui, |ui| {
                            for p in self.planes() {
                                ui.selectable_value(&mut pick, p, self.plane_name(p));
                            }
                        })
                        .response,
                );
            });
            if pick != cur {
                self.form.rot_plane = Some(pick);
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Угол, °"));
                reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.rot_angle).speed(1.0).range(-360.0..=360.0)));
                if ui
                    .add_enabled(align.is_some(), egui::Button::new(crate::i18n::tr("∥ оси")))
                    .on_hover_text(
                        "Угол, при котором проекция отрезка (прямой) станет параллельной оси проекций — \
                         на другой плоскости отрезок будет в натуральную величину",
                    )
                    .clicked()
                    && let Some(a) = align
                {
                    self.form.rot_angle = (a * 100.0).round() / 100.0;
                }
            });
            if tool == Tool::Move {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Сдвиг на эпюре: →"));
                    reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.move_shift.0).speed(0.5)));
                    ui.label("↓");
                    reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.move_shift.1).speed(0.5)));
                });
            }
        }
        if matches!(tool, Tool::Point) {
            let axes = self.point_axes();
            if !axes.is_empty() {
                let cur = self.form.pt_axis.filter(|a| axes.contains(a)).unwrap_or(axes[0]);
                let mut pick = cur;
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Ось перехода"));
                    underline(
                        &egui::ComboBox::from_id_salt("dlg_pt_axis")
                            .width(170.0)
                            .selected_text(self.axis_label(cur.0, cur.1))
                            .show_ui(ui, |ui| {
                                for a in &axes {
                                    ui.selectable_value(&mut pick, *a, self.axis_label(a.0, a.1));
                                }
                            })
                            .response,
                    );
                });
                if pick != cur || self.form.pt_axis.is_none() {
                    if pick != cur {
                        self.form.reset_input();
                    }
                    self.form.pt_axis = Some(pick);
                }
            }
        }
        let level_axis = (tool == Tool::Circle && self.form.circle_mode == CircleMode::Level)
            || (tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Torus);
        let has_r = level_axis || (tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Sphere);
        egui::Grid::new("dlg_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            // у вращения имена даются по исходным: A → A₁
            if !matches!(tool, Tool::Rotate | Tool::Move | Tool::Align | Tool::EpLine | Tool::TrueLen) {
                ui.label(crate::i18n::tr("Имя"));
                reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(&mut self.form.name).desired_width(150.0)));
                ui.end_row();
            }
            if tool == Tool::CurveEq {
                ui.label(crate::i18n::tr("Готовая"));
                let mut pick = None;
                underline(
                    &egui::ComboBox::from_id_salt("dlg_eq_preset")
                        .width(170.0)
                        .selected_text(
                            EQ_PRESETS
                                .iter()
                                .find(|(_, f)| f[..3] == self.form.eq.each_ref().map(|s| s.as_str()))
                                .map(|(n, _)| *n)
                                .unwrap_or("своя"),
                        )
                        .show_ui(ui, |ui| {
                            for (i, (n, _)) in EQ_PRESETS.iter().enumerate() {
                                if ui.selectable_label(false, *n).clicked() {
                                    pick = Some(i);
                                }
                            }
                        })
                        .response,
                );
                if let Some(i) = pick {
                    self.form.set_eq_preset(i);
                }
                ui.end_row();
                for (i, c) in ["x(t) =", "y(t) =", "z(t) ="].iter().enumerate() {
                    ui.label(*c);
                    reg(
                        &mut self.form.fields,
                        false,
                        ui.add(egui::TextEdit::singleline(&mut self.form.eq[i]).desired_width(170.0).code_editor()),
                    );
                    ui.end_row();
                }
                ui.label(crate::i18n::tr("t от … до"));
                ui.horizontal(|ui| {
                    for i in 0..2 {
                        reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(&mut self.form.eq_t[i]).desired_width(78.0)));
                    }
                });
                ui.end_row();
                ui.label("");
                if ui.checkbox(&mut self.form.eq_origin, "от точки (x, y, z — смещения)").changed() {
                    self.form.reset_input();
                }
                ui.end_row();
                // проверка формул на лету
                let check = eval_const(&self.form.eq_t[0])
                    .and_then(|a| Ok((a, eval_const(&self.form.eq_t[1])?)))
                    .and_then(|(a, b)| eval_curve_eq(self.form.eq.each_ref().map(|s| s.as_str()), a, b, CURVE_EQ_SAMPLES));
                ui.label("");
                match check {
                    Ok((pts, closed)) => {
                        let len: f64 = pts.windows(2).map(|w| (w[1] - w[0]).len()).sum();
                        ui.label(
                            RichText::new(format!("✔ длина ≈ {}{}", fmt(len), if closed { ", замкнутая" } else { "" }))
                                .small()
                                .color(themed(Color32::from_rgb(30, 130, 60), Color32::from_rgb(120, 210, 140))),
                        );
                    }
                    Err(e) => {
                        ui.label(RichText::new(e).small().color(Color32::from_rgb(200, 60, 50)));
                    }
                }
                ui.end_row();
            }
            if tool == Tool::Point {
                for (i, c) in ["x", "y", "z"].iter().enumerate() {
                    ui.label(*c);
                    reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.xyz[i]).speed(0.5)));
                    ui.end_row();
                }
            }
            if level_axis {
                ui.label(crate::i18n::tr("Плоскость"));
                let axis = self.form.axis.get_or_insert(Axis::Z);
                ui.vertical(|ui| {
                    ui.radio_value(axis, Axis::Z, "горизонтальная ∥ π₁");
                    ui.radio_value(axis, Axis::Y, "фронтальная ∥ π₂");
                    ui.radio_value(axis, Axis::X, "профильная ∥ π₃");
                });
                ui.end_row();
            }
            if has_r {
                ui.label(if tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Torus {
                    "R (до оси трубки)"
                } else {
                    "Радиус R"
                });
                reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.radius).speed(0.5).range(0.1..=1000.0)));
                ui.end_row();
            }
            if tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Ellipsoid {
                for (i, c) in ["Полуось по x", "Полуось по y", "Полуось по z"].iter().enumerate() {
                    ui.label(*c);
                    reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.semi[i]).speed(0.5).range(0.1..=1000.0)));
                    ui.end_row();
                }
            }
            if tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Torus {
                ui.label(crate::i18n::tr("r (трубки)"));
                reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.small).speed(0.25).range(0.1..=1000.0)));
                ui.end_row();
            }
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Level {
                ui.label(crate::i18n::tr("Вид"));
                let axis = self.form.axis.get_or_insert(Axis::Z);
                ui.vertical(|ui| {
                    ui.radio_value(axis, Axis::Z, "горизонтальная ∥ π₁");
                    ui.radio_value(axis, Axis::Y, "фронтальная ∥ π₂");
                    ui.radio_value(axis, Axis::X, "профильная ∥ π₃");
                });
                ui.end_row();
                ui.label("c");
                reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.level).speed(0.5)));
                ui.end_row();
            }
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Traces {
                if self.form.traces == [0.0; 3] {
                    self.form.traces = [90.0, 30.0, 45.0];
                }
                let labels = ["x точки схода X", "угол h₀ с осью x, °", "угол f₀ с осью x, °"];
                for (i, l) in labels.iter().enumerate() {
                    ui.label(*l);
                    let dv = egui::DragValue::new(&mut self.form.traces[i]).speed(if i == 0 { 0.5 } else { 1.0 });
                    let dv = if i == 0 { dv } else { dv.range(-180.0..=180.0) };
                    reg(&mut self.form.fields, true, ui.add(dv));
                    ui.end_row();
                }
            }
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Projecting {
                ui.label(crate::i18n::tr("Вид"));
                let k = self.form.proj.get_or_insert(ProjKind::Horizontal);
                ui.vertical(|ui| {
                    ui.radio_value(k, ProjKind::Horizontal, "горизонтально-проецирующая");
                    ui.radio_value(k, ProjKind::Frontal, "фронтально-проецирующая");
                    ui.radio_value(k, ProjKind::Profile, "профильно-проецирующая");
                });
                ui.end_row();
            }
            let spec = self.form.slot_spec();
            for (i, (label, _)) in spec.iter().enumerate() {
                self.selection_box(ui, label, i);
            }
            if matches!(tool, Tool::Rotate | Tool::Move) && self.form.slots.len() >= 2 {
                let n = self.form.slots.len();
                for i in 2..=n {
                    self.selection_box(ui, &format!("Объект {i}"), i);
                }
            }
            if tool == Tool::Align && self.form.slots.len() >= spec.len() {
                let n = self.form.slots.len();
                for i in spec.len()..=n {
                    self.selection_box(ui, &format!("Объект {}", i + 2 - spec.len()), i);
                }
            }
            if tool == Tool::Sweep && self.form.slots.len() >= 2 {
                let n = self.form.slots.len();
                for i in 2..=n {
                    self.selection_box(ui, &format!("Направляющая {i}"), i);
                }
            }
            if tool == Tool::Loft {
                let n = self.form.slots.len();
                for i in 0..=n {
                    self.selection_box(ui, &format!("Сечение {}", i + 1), i);
                }
            }
            if matches!(tool, Tool::Prism | Tool::Pyramid) {
                let n = self.form.slots.len();
                let k = if self.form.poly_closed { n } else { n + 1 };
                for i in 0..k {
                    self.selection_box(ui, &format!("Основание {}", i + 1), i);
                }
            }
            if matches!(tool, Tool::Spline | Tool::Bezier) {
                let n = self.form.slots.len();
                for i in 0..=n {
                    self.selection_box(ui, &format!("Точка {}", i + 1), i);
                }
            }
        });
        let note = match tool {
            Tool::Point => "✔ — создать по координатам, или щёлкните на эпюре.",
            Tool::Align => {
                "Создаются копии A → A₀ в совмещённом положении: в поле плоскости проекций они \
                            в натуральную величину и следуют за исходными. На эпюре — пути точек (⊥ оси) и, \
                            для выбранной точки, построение радиуса прямоугольным треугольником. \
                            «Положение» — промежуточные положения при повороте (наглядно в 3D)."
            }
            Tool::Move => {
                "Угол: плюс — против часовой стрелки; сдвиг — смещение проекции на эпюре (вправо, вниз). \
                           Создаётся перемещённая копия (A → A₁); её проекцию в поле плоскости можно \
                           перетаскивать — вместе с ней сдвигается вся фигура."
            }
            Tool::Rotate => {
                "Плюс — против часовой стрелки на эпюре. Создаётся повёрнутая копия (A → A₁), \
                             она следует за исходным объектом."
            }
            Tool::Spline => "✔ / Enter — готово; щелчок по первой точке — замкнуть кривую.",
            Tool::Bezier => {
                "Кривая проходит через первую и последнюю точки и касается опорной ломаной \
                             (на эпюре — штриховая). ✔ / Enter — готово; щелчок по первой точке — замкнуть."
            }
            Tool::Loft => {
                "Сечения соединяются гладко (два — прямыми); все сечения — замкнутые или все \
                           незамкнутые. Порядок выбора — порядок сечений."
            }
            Tool::Sweep => {
                "С одной направляющей сечение переносится параллельно; с несколькими — точки \
                            сечения у начал направляющих скользят по ним, остальные смещаются плавно. \
                            Начинайте направляющие на сечении."
            }
            Tool::CurveEq => {
                "Переменная t; π — pi; функции sin, cos, tan, sqrt, exp, ln, abs, atan2…; \
                              степень — ^; умножение можно не писать: 2t, 25cos(t). Ось x — к началу координат O, \
                              y — к наблюдателю, z — вверх."
            }
            Tool::Ruled => match self.form.ruled_mode {
                RuledMode::Cylinder => "Образующие ∥ отрезку и равны ему по длине.",
                RuledMode::CylinderToPlane => "Образующие ∥ прямой, проведены от направляющей до плоскости.",
                RuledMode::Cone => "Образующие соединяют точки направляющей с вершиной.",
                RuledMode::TwoDirectrices => {
                    "Образующие соединяют соответственные точки направляющих \
                     (две прямые — косая плоскость/гиперб. параболоид, кривые — цилиндроид)."
                }
            },
            Tool::NonRuled if self.form.surf_mode == SurfMode::Revolution => {
                "Образующая (прямая или кривая) вращается вокруг оси; поверхность ограничена её концами."
            }
            _ => "",
        };
        if !note.is_empty() {
            ui.label(RichText::new(note).small().weak());
        }
    }
}
