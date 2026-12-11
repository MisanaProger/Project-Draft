//! Окна: размер, переименование, лист, JSON; данные для отрисовки видов.

use super::*;

impl DgApp {
    /// Начать редактирование значения размера на чертеже.
    pub(super) fn start_edit(&mut self, cid: Id) {
        self.selected_c = Some(cid);
        self.sel.clear();
        if let Some(v) = self.scene.constraints.iter().find(|c| c.id == cid).and_then(|c| c.kind.value()) {
            self.editing = Some((cid, fmt(v)));
        }
    }

    /// Поле ввода значения размера прямо у его подписи на эпюре.
    pub(super) fn dim_editor(&mut self, ctx: &egui::Context) {
        let Some((cid, text)) = &mut self.editing else { return };
        let cid = *cid;
        let Some(c) = self.scene.constraints.iter().find(|c| c.id == cid) else {
            self.editing = None;
            return;
        };
        let angle = c.kind.is_angle();
        let pos = self
            .note_rects
            .iter()
            .rev()
            .find(|(id, _)| *id == cid)
            .map(|(_, r)| r.left_top() - egui::vec2(4.0, 4.0))
            .unwrap_or_else(|| ctx.content_rect().center());
        let mut commit = false;
        let mut cancel = false;
        egui::Area::new(egui::Id::unique("dim_editor")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(text).desired_width(64.0).font(egui::TextStyle::Monospace));
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if angle {
                        ui.label("°");
                    }
                    if ui.small_button("✔").clicked() {
                        commit = true;
                    }
                    if r.lost_focus() {
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            commit = true;
                        } else {
                            cancel = true;
                        }
                    }
                });
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if commit {
            let parsed = text.trim().replace(',', ".").parse::<f64>();
            match parsed {
                Ok(v) if v >= 0.0 && (!angle || v <= 180.0) => {
                    if self.set_dim_value(cid, v) {
                        self.form.message = Some((true, "Размер изменён".into()));
                    }
                    self.editing = None;
                }
                _ => self.form.message = Some((false, "Неверное значение размера".into())),
            }
        } else if cancel {
            self.editing = None;
        }
    }

    pub(super) fn rename_window(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = &mut self.renaming else { return };
        let mut done = false;
        let mut cancel = false;
        egui::Window::new("Переименовать").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                let r = ui.text_edit_singleline(name);
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = true;
                }
                ui.horizontal(|ui| {
                    done |= ui.button("OK").clicked();
                    cancel = ui.button(crate::i18n::tr("Отмена")).clicked();
                });
            },
        );
        if done {
            let (id, name) = (*id, name.trim().to_string());
            if !name.is_empty()
                && let Some(o) = self.scene.get_mut(id)
            {
                o.name = name;
            }
            self.renaming = None;
        } else if cancel {
            self.renaming = None;
        }
    }

    /// Параметры листа: формат, масштаб, положение и графы основной надписи.
    pub(super) fn sheet_window(&mut self, ctx: &egui::Context) {
        if !self.sheet_win {
            return;
        }
        let mut open = true;
        let mut place = false;
        let mut export = None;
        egui::Window::new("Лист и основная надпись")
            .open(&mut open)
            .default_width(330.0)
            .show(ctx, |ui| {
                ui.checkbox(&mut self.settings.sheet_mode, "Показывать эпюр на листе");
                let d = &mut self.scene.sheet;
                egui::Grid::new("sheet_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    ui.label("Формат");
                    egui::ComboBox::from_id_salt("sheet_fmt").selected_text(d.format.label()).show_ui(ui, |ui| {
                        for f in crate::gost::Format::ALL {
                            ui.selectable_value(&mut d.format, f, f.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Масштаб");
                    egui::ComboBox::from_id_salt("sheet_scale").selected_text(crate::gost::scale_label(d.scale)).show_ui(ui, |ui| {
                        for sc in crate::gost::SCALES {
                            ui.selectable_value(&mut d.scale, sc, crate::gost::scale_label(sc));
                        }
                    });
                    ui.end_row();
                    let field = |ui: &mut egui::Ui, label: &str, v: &mut String| {
                        ui.label(label);
                        ui.add(egui::TextEdit::singleline(v).desired_width(200.0));
                        ui.end_row();
                    };
                    field(ui, "Наименование", &mut d.title);
                    field(ui, "Обозначение", &mut d.code);
                    field(ui, "Разработал", &mut d.author);
                    field(ui, "Проверил", &mut d.checker);
                    field(ui, "Утвердил", &mut d.approver);
                    field(ui, "Дата", &mut d.date);
                    field(ui, "Материал / группа", &mut d.material);
                    field(ui, "Организация", &mut d.org);
                    ui.label("Лист / листов");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut d.sheet_no).range(1..=99));
                        ui.add(egui::DragValue::new(&mut d.sheets).range(1..=99));
                    });
                    ui.end_row();
                });
                if let Some(pos) = &mut d.pos {
                    ui.horizontal(|ui| {
                        ui.label("Положение листа:");
                        ui.add(egui::DragValue::new(&mut pos.0).speed(1.0).prefix("x "));
                        ui.add(egui::DragValue::new(&mut pos.1).speed(1.0).prefix("y "));
                    });
                }
                if ui
                    .button("Подобрать масштаб и разместить по центру")
                    .on_hover_text("Наибольший масштаб по ГОСТ 2.302 (не крупнее 1:1, если чертёж помещается), чертёж — в середине поля над основной надписью")
                    .clicked()
                {
                    place = true;
                }
                ui.checkbox(&mut self.settings.sheet_color, "Цветные линии (иначе — чёрные, как при печати)");
                ui.horizontal(|ui| {
                    if ui.button("Сохранить PDF").clicked() {
                        export = Some("pdf");
                    }
                    if ui.button("Сохранить SVG").clicked() {
                        export = Some("svg");
                    }
                    if ui.button("Сохранить DXF").clicked() {
                        export = Some("dxf");
                    }
                });
                ui.small("PDF печатайте в масштабе 100 % («Фактический размер»).");
            });
        if place {
            // положение пересчитает вид при следующей отрисовке
            self.scene.sheet.pos = None;
            self.settings.sheet_mode = true;
            self.view2d.reset();
        }
        if let Some(k) = export {
            self.settings.sheet_mode = true;
            self.export_kind = k;
            self.view2d.capture = true;
        }
        if !open {
            self.sheet_win = false;
        }
    }

    /// Окно «Вставить решение»: ответ нейросети целиком — ссылка, запись построения или
    /// JSON (когда ссылка в чате обрезается или слишком длинная).
    pub(super) fn paste_window(&mut self, ctx: &egui::Context) {
        let Some(text) = &mut self.paste_win else { return };
        let mut open = true;
        let mut go = None;
        egui::Window::new("Вставить решение").open(&mut open).default_size([460.0, 360.0]).show(ctx, |ui| {
            ui.label(
                "Вставьте ответ нейросети: ссылку на Project Draft, запись построения \
                 (A(10,20,30);B(…);AB=seg(A,B)… — можно по оператору в строке) или JSON сцены. \
                 Лишний текст вокруг блока кода ```…``` не мешает.",
            );
            ui.horizontal(|ui| {
                if ui.add_enabled(!text.trim().is_empty(), egui::Button::new("Открыть")).clicked() {
                    go = Some(text.clone());
                }
                ui.label(RichText::new("Ctrl+V на чертеже делает то же самое").small().weak());
            });
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(text)
                        .code_editor()
                        .hint_text("A(95,10,15);B(55,60,65);…")
                        .desired_rows(12)
                        .desired_width(f32::INFINITY),
                );
            });
        });
        if let Some(t) = go {
            if self.open_solution(ctx, &t, "вставленного текста") {
                self.paste_win = None;
            }
        } else if !open {
            self.paste_win = None;
        }
    }

    pub(super) fn json_window(&mut self, ctx: &egui::Context) {
        let Some((text, err)) = &mut self.json else { return };
        let mut open = true;
        let mut load = None;
        egui::Window::new("Сцена в формате JSON").open(&mut open).default_size([420.0, 420.0]).show(ctx, |ui| {
            ui.label("Скопируйте текст, чтобы сохранить сцену, или вставьте свой и нажмите «Загрузить».");
            if ui.button("Загрузить").clicked() {
                match serde_json::from_str::<Scene>(text) {
                    Ok(mut s) => {
                        s.migrate_plane_names();
                        load = Some(s)
                    }
                    Err(e) => *err = Some(e.to_string()),
                }
            }
            if let Some(e) = err {
                ui.colored_label(red(), e.as_str());
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(text).code_editor().desired_width(f32::INFINITY));
            });
        });
        if let Some(mut s) = load {
            let max_c = s.constraints.iter().map(|c| c.id + 1).max().unwrap_or(0);
            s.next_id = s.objects.iter().map(|o| o.id + 1).max().unwrap_or(0).max(max_c).max(s.next_id);
            self.load_scene(s);
            self.json = None;
        } else if !open {
            self.json = None;
        }
    }

    pub(super) fn overlay(&self, geo: &HashMap<Id, Geo>, bx: &crate::geom::Aabb) -> Overlay {
        let creates_points = matches!(self.form.tool, Tool::Point | Tool::Segment | Tool::Line);
        let menu = self.plane_menu.and_then(|(i, side)| self.all_axes(geo).get(i).map(|a| (*a, side)));
        let pair = match menu {
            Some((a, _)) => Some(a),
            None if creates_points => self.point_axis(geo),
            None => None,
        };
        let ax = pair.and_then(|(a, b)| self.axis_geom(a, b, geo));
        let mut ov = Overlay {
            pending: self.form.pending,
            aux_first: self.form.aux_first,
            notes: Vec::new(),
            placing: matches!(self.form.tool, Tool::Point | Tool::Dimension | Tool::Segment | Tool::Line | Tool::Annot),
            hl_axis: ax.map(|g| (g.o2, g.du)),
            pending_link: match (self.form.pending_aux, ax) {
                (Some((_, w)), Some(g)) => Some((w, g.dv)),
                _ => None,
            },
            rubber: if matches!(self.form.tool, Tool::Segment | Tool::Line) {
                self.form.slots.first().and_then(|id| geo.get(id)).and_then(|g| g.as_point())
            } else {
                None
            },
            rot_preview: self.rot_preview(geo),
            ep_first: if self.form.tool == Tool::EpLine { self.form.ep_first.and_then(|p| p.resolve(geo)) } else { None },
            hl_planes: menu
                .map(|((a, b), side)| {
                    [(a, side == 0), (b, side == 1)].into_iter().filter_map(|(p, on)| self.hl_plane(p, geo).map(|h| (h, on))).collect()
                })
                .unwrap_or_default(),
        };
        if self.settings.show_constraints {
            for c in self.scene.constraints.iter().filter(|c| c.enabled) {
                if let Some(at) = constraints::anchor(&c.kind, geo, bx) {
                    ov.notes.push(Note {
                        at,
                        proj: c.proj,
                        text: constraints::glyph(&c.kind),
                        ok: !self.conflicts.contains(&c.id) && constraints::error(c, geo).is_some_and(|e| e <= constraints::SATISFIED),
                        selected: self.selected_c == Some(c.id),
                        cid: c.id,
                    });
                }
            }
        }
        ov
    }

    pub(super) fn highlighted(&self) -> Vec<Id> {
        let mut v: Vec<Id> = self.sel.iter().map(|s| s.0).collect();
        v.extend(self.form.slots.iter().copied());
        if let Some(c) = self.selected_c.and_then(|id| self.scene.constraints.iter().find(|c| c.id == id)) {
            v.extend(c.kind.refs());
        }
        v
    }
}
