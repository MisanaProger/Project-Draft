//! Главное окно приложения: панель построений + два вьюпорта.

use crate::common::*;
use crate::geom::V3;
use crate::scene::*;
use crate::view2d::View2D;
use crate::view3d::View3D;
use egui::{Color32, RichText};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    PointXYZ,
    PointLL,
    PointLP,
    Segment,
    Line,
    LinePP,
    Plane,
}

impl Tool {
    const ALL: [Tool; 7] = [
        Tool::PointXYZ,
        Tool::PointLL,
        Tool::PointLP,
        Tool::Segment,
        Tool::Line,
        Tool::LinePP,
        Tool::Plane,
    ];
    fn title(self) -> &'static str {
        match self {
            Tool::PointXYZ => "Точка по координатам",
            Tool::PointLL => "Точка пересечения прямых",
            Tool::PointLP => "Точка пересечения прямой и плоскости",
            Tool::Segment => "Отрезок по двум точкам",
            Tool::Line => "Прямая через две точки",
            Tool::LinePP => "Прямая пересечения плоскостей",
            Tool::Plane => "Плоскость",
        }
    }
    fn result_kind(self) -> Kind {
        match self {
            Tool::PointXYZ | Tool::PointLL | Tool::PointLP => Kind::Point,
            Tool::Segment | Tool::Line | Tool::LinePP => Kind::Linear,
            Tool::Plane => Kind::Plane,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum PlaneMode {
    #[default]
    ThreePoints,
    PointLine,
    TwoLines,
    Level,
    Projecting,
    Perp,
    Parallel,
}

impl PlaneMode {
    const ALL: [PlaneMode; 7] = [
        PlaneMode::ThreePoints,
        PlaneMode::PointLine,
        PlaneMode::TwoLines,
        PlaneMode::Level,
        PlaneMode::Projecting,
        PlaneMode::Perp,
        PlaneMode::Parallel,
    ];
    fn title(self) -> &'static str {
        match self {
            PlaneMode::ThreePoints => "по трём точкам",
            PlaneMode::PointLine => "через точку и прямую",
            PlaneMode::TwoLines => "через две прямые",
            PlaneMode::Level => "плоскость уровня",
            PlaneMode::Projecting => "проецирующая через прямую",
            PlaneMode::Perp => "через точку ⊥ прямой",
            PlaneMode::Parallel => "через точку ∥ плоскости",
        }
    }
}

#[derive(Default)]
struct Form {
    tool: Tool,
    plane_mode: PlaneMode,
    name: String,
    xyz: [f64; 3],
    slots: [Option<Id>; 3],
    axis: Option<Axis>,
    level: f64,
    proj: Option<ProjKind>,
    message: Option<(bool, String)>,
}

impl Form {
    fn slot_spec(&self) -> Vec<(&'static str, Kind)> {
        use Kind::*;
        match self.tool {
            Tool::PointXYZ => vec![],
            Tool::PointLL => vec![("Прямая 1", Linear), ("Прямая 2", Linear)],
            Tool::PointLP => vec![("Прямая", Linear), ("Плоскость", Plane)],
            Tool::Segment | Tool::Line => vec![("Точка 1", Point), ("Точка 2", Point)],
            Tool::LinePP => vec![("Плоскость 1", Plane), ("Плоскость 2", Plane)],
            Tool::Plane => match self.plane_mode {
                PlaneMode::ThreePoints => {
                    vec![("Точка 1", Point), ("Точка 2", Point), ("Точка 3", Point)]
                }
                PlaneMode::PointLine => vec![("Точка", Point), ("Прямая", Linear)],
                PlaneMode::TwoLines => vec![("Прямая 1", Linear), ("Прямая 2", Linear)],
                PlaneMode::Level => vec![],
                PlaneMode::Projecting => vec![("Прямая", Linear)],
                PlaneMode::Perp => vec![("Точка", Point), ("Прямая", Linear)],
                PlaneMode::Parallel => vec![("Точка", Point), ("Плоскость", Plane)],
            },
        }
    }

    fn build(&self) -> Result<Def, String> {
        let spec = self.slot_spec();
        let mut ids = Vec::new();
        for (i, (label, _)) in spec.iter().enumerate() {
            ids.push(self.slots[i].ok_or_else(|| format!("Не выбрано: {label}"))?);
        }
        for i in 0..ids.len() {
            for j in i + 1..ids.len() {
                if ids[i] == ids[j] {
                    return Err("Выбраны одинаковые объекты".into());
                }
            }
        }
        let [x, y, z] = self.xyz;
        Ok(match self.tool {
            Tool::PointXYZ => Def::Point { p: V3::new(x, y, z) },
            Tool::PointLL => Def::PointLL { a: ids[0], b: ids[1] },
            Tool::PointLP => Def::PointLP { line: ids[0], plane: ids[1] },
            Tool::Segment => Def::Segment { a: ids[0], b: ids[1] },
            Tool::Line => Def::Line { a: ids[0], b: ids[1] },
            Tool::LinePP => Def::LinePP { a: ids[0], b: ids[1] },
            Tool::Plane => match self.plane_mode {
                PlaneMode::ThreePoints => Def::Plane3P { a: ids[0], b: ids[1], c: ids[2] },
                PlaneMode::PointLine => Def::PlanePL { p: ids[0], line: ids[1] },
                PlaneMode::TwoLines => Def::PlaneLL { a: ids[0], b: ids[1] },
                PlaneMode::Level => Def::PlaneLevel {
                    axis: self.axis.unwrap_or(Axis::Z),
                    value: self.level,
                },
                PlaneMode::Projecting => Def::PlaneProj {
                    kind: self.proj.unwrap_or(ProjKind::Horizontal),
                    line: ids[0],
                },
                PlaneMode::Perp => Def::PlanePerp { p: ids[0], line: ids[1] },
                PlaneMode::Parallel => Def::PlanePar { p: ids[0], plane: ids[1] },
            },
        })
    }

    /// Щелчок по объекту во вьюпорте заполняет первый подходящий пустой слот.
    fn offer(&mut self, id: Id, kind: Kind) -> bool {
        let spec = self.slot_spec();
        if self.slots[..spec.len()].contains(&Some(id)) {
            return false;
        }
        for (i, (_, k)) in spec.iter().enumerate() {
            if *k == kind && self.slots[i].is_none() {
                self.slots[i] = Some(id);
                return true;
            }
        }
        false
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct DgApp {
    scene: Scene,
    settings: Settings,
    view2d: View2D,
    view3d: View3D,
    #[serde(skip)]
    form: Form,
    #[serde(skip)]
    selected: Option<Id>,
    #[serde(skip)]
    json: Option<(String, Option<String>)>,
}

impl Default for DgApp {
    fn default() -> Self {
        Self {
            scene: Scene::demo(),
            settings: Settings::default(),
            view2d: View2D::default(),
            view3d: View3D::default(),
            form: Form::default(),
            selected: None,
            json: None,
        }
    }
}

impl DgApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let mut app: DgApp = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        app.form.name = app.scene.suggest_name(Kind::Point);
        app
    }

    fn handle_pick(&mut self, picked: Option<Id>) {
        self.selected = picked;
        if let Some(id) = picked
            && let Some(o) = self.scene.get(id)
        {
            let k = o.def.kind();
            self.form.offer(id, k);
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui, geo: &std::collections::HashMap<Id, Geo>) {
        ui.add_space(4.0);
        ui.heading("Начертательная геометрия");
        ui.label(RichText::new("эпюр Монжа + 3D").weak());
        ui.separator();

        // ---------------- построение
        ui.label(RichText::new("Построение").strong());
        let before = (self.form.tool, self.form.plane_mode);
        egui::ComboBox::from_id_salt("tool")
            .width(270.0)
            .selected_text(self.form.tool.title())
            .show_ui(ui, |ui| {
                for t in Tool::ALL {
                    ui.selectable_value(&mut self.form.tool, t, t.title());
                }
            });
        if self.form.tool == Tool::Plane {
            egui::ComboBox::from_id_salt("plane_mode")
                .width(270.0)
                .selected_text(self.form.plane_mode.title())
                .show_ui(ui, |ui| {
                    for m in PlaneMode::ALL {
                        ui.selectable_value(&mut self.form.plane_mode, m, m.title());
                    }
                });
        }
        if before != (self.form.tool, self.form.plane_mode) {
            self.form.slots = [None; 3];
            self.form.message = None;
            self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        }

        egui::Grid::new("form_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Имя");
            ui.add(egui::TextEdit::singleline(&mut self.form.name).desired_width(150.0));
            ui.end_row();

            if self.form.tool == Tool::PointXYZ {
                for (i, c) in ["x", "y", "z"].iter().enumerate() {
                    ui.label(*c);
                    ui.add(egui::DragValue::new(&mut self.form.xyz[i]).speed(0.5));
                    ui.end_row();
                }
            }
            if self.form.tool == Tool::Plane && self.form.plane_mode == PlaneMode::Level {
                ui.label("Вид");
                let axis = self.form.axis.get_or_insert(Axis::Z);
                ui.vertical(|ui| {
                    ui.radio_value(axis, Axis::Z, "горизонтальная (z = c) ∥ П₁");
                    ui.radio_value(axis, Axis::Y, "фронтальная (y = c) ∥ П₂");
                    ui.radio_value(axis, Axis::X, "профильная (x = c) ∥ П₃");
                });
                ui.end_row();
                ui.label("c");
                ui.add(egui::DragValue::new(&mut self.form.level).speed(0.5));
                ui.end_row();
            }
            if self.form.tool == Tool::Plane && self.form.plane_mode == PlaneMode::Projecting {
                ui.label("Вид");
                let k = self.form.proj.get_or_insert(ProjKind::Horizontal);
                ui.vertical(|ui| {
                    ui.radio_value(k, ProjKind::Horizontal, "горизонтально-проецирующая");
                    ui.radio_value(k, ProjKind::Frontal, "фронтально-проецирующая");
                    ui.radio_value(k, ProjKind::Profile, "профильно-проецирующая");
                });
                ui.end_row();
            }

            let spec = self.form.slot_spec();
            for (i, (label, kind)) in spec.iter().enumerate() {
                ui.label(*label);
                let cur = self.form.slots[i]
                    .and_then(|id| self.scene.get(id))
                    .map(|o| o.name.clone())
                    .unwrap_or_else(|| "— выбрать —".into());
                egui::ComboBox::from_id_salt(("slot", i))
                    .width(150.0)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for o in self.scene.of_kind(*kind) {
                            let txt = format!("{}   {}", o.name, self.scene.describe(&o.def));
                            ui.selectable_value(&mut self.form.slots[i], Some(o.id), txt);
                        }
                    });
                ui.end_row();
            }
        });
        if !self.form.slot_spec().is_empty() {
            ui.label(
                RichText::new("Подсказка: объекты можно выбирать щелчком на эпюре или в 3D.")
                    .small()
                    .weak(),
            );
        }
        ui.horizontal(|ui| {
            if ui.button(RichText::new("➕ Создать").strong()).clicked() {
                match self.form.build() {
                    Ok(def) => {
                        let kind = def.kind();
                        let id = self.scene.add(self.form.name.clone(), def);
                        let name = self.scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
                        let g = self.scene.evaluate();
                        self.form.message = Some(match g.get(&id) {
                            Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
                            _ => (true, format!("Создан объект {name}")),
                        });
                        self.selected = Some(id);
                        self.form.slots = [None; 3];
                        self.form.name = self.scene.suggest_name(kind);
                    }
                    Err(e) => self.form.message = Some((false, e)),
                }
            }
            if ui.button("Сбросить выбор").clicked() {
                self.form.slots = [None; 3];
                self.form.message = None;
            }
        });
        if let Some((ok, msg)) = &self.form.message {
            let c = if *ok { Color32::from_rgb(30, 130, 60) } else { Color32::from_rgb(200, 40, 40) };
            ui.colored_label(c, msg);
        }

        ui.separator();

        // ---------------- список объектов
        ui.label(RichText::new("Объекты").strong());
        let mut to_delete = None;
        let mut new_sel = None;
        egui::ScrollArea::vertical()
            .id_salt("objects")
            .max_height(260.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for o in self.scene.objects.iter_mut() {
                    let invalid = matches!(geo.get(&o.id), Some(Geo::Invalid(_)));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut o.visible, "");
                        ui.color_edit_button_srgb(&mut o.color);
                        let icon = match o.def.kind() {
                            Kind::Point => "•",
                            Kind::Linear => "╱",
                            Kind::Plane => "▱",
                        };
                        let mut txt = RichText::new(format!("{icon} {}", o.name)).strong();
                        if invalid {
                            txt = txt.color(Color32::from_rgb(200, 40, 40));
                        }
                        if ui.selectable_label(self.selected == Some(o.id), txt).clicked() {
                            new_sel = Some(o.id);
                        }
                        if ui.small_button("✖").on_hover_text("Удалить").clicked() {
                            to_delete = Some(o.id);
                        }
                    });
                }
            });
        if let Some(id) = new_sel {
            self.handle_pick(Some(id));
        }
        if let Some(id) = to_delete {
            self.scene.remove_cascade(id);
            self.selected = None;
            self.form.slots = [None; 3];
        }

        // ---------------- свойства выбранного
        if let Some(id) = self.selected
            && self.scene.get(id).is_some()
        {
            ui.separator();
            let desc = self.scene.describe(&self.scene.get(id).unwrap().def);
            let deps = self.scene.dependents(id).len() - 1;
            let o = self.scene.get_mut(id).unwrap();
            ui.label(RichText::new("Свойства").strong());
            egui::Grid::new("props").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label("Имя");
                ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(150.0));
                ui.end_row();
                ui.label("Задание");
                ui.label(desc);
                ui.end_row();
                match &mut o.def {
                    Def::Point { p } => {
                        for (lbl, v) in [("x", &mut p.x), ("y", &mut p.y), ("z", &mut p.z)] {
                            ui.label(lbl);
                            ui.add(egui::DragValue::new(v).speed(0.5));
                            ui.end_row();
                        }
                    }
                    Def::PlaneLevel { value, .. } => {
                        ui.label("c");
                        ui.add(egui::DragValue::new(value).speed(0.5));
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
                    Some(Geo::Segment(a, b)) => {
                        ui.label("Длина");
                        ui.label(fmt((*b - *a).len()));
                        ui.end_row();
                    }
                    Some(Geo::Plane(pl, _)) => {
                        ui.label("Уравнение");
                        ui.label(plane_equation(pl));
                        ui.end_row();
                    }
                    Some(Geo::Invalid(e)) => {
                        ui.label("Ошибка");
                        ui.colored_label(Color32::from_rgb(200, 40, 40), e);
                        ui.end_row();
                    }
                    _ => {}
                }
            });
            let lbl = if deps > 0 {
                format!("Удалить (и {deps} зависимых)")
            } else {
                "Удалить".to_string()
            };
            if ui.button(lbl).clicked() {
                self.scene.remove_cascade(id);
                self.selected = None;
                self.form.slots = [None; 3];
            }
        }

        ui.separator();

        // ---------------- настройки
        egui::CollapsingHeader::new(RichText::new("Отображение").strong())
            .default_open(true)
            .show(ui, |ui| {
                let s = &mut self.settings;
                ui.checkbox(&mut s.show_p3, "Профильная плоскость П₃");
                ui.checkbox(&mut s.show_links, "Линии связи на эпюре");
                ui.checkbox(&mut s.show_traces, "Следы плоскостей");
                ui.checkbox(&mut s.show_3d_projections, "Проекции объектов в 3D");
                ui.checkbox(&mut s.show_hidden, "Невидимые линии в 3D (пунктир)");
                ui.checkbox(&mut s.show_labels, "Подписи");
                ui.checkbox(&mut s.show_grid, "Сетка на эпюре");
                ui.horizontal(|ui| {
                    ui.label("Привязка при перетаскивании:");
                    ui.add(egui::DragValue::new(&mut s.snap).speed(0.1).range(0.0..=50.0));
                });
            });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Вписать вид").clicked() {
                self.view2d.reset();
                let g = self.scene.evaluate();
                self.view3d.fit(&work_box(&g));
            }
            if ui.button("Пример").clicked() {
                self.scene = Scene::demo();
                self.selected = None;
                self.form.slots = [None; 3];
            }
            if ui.button("Очистить").clicked() {
                self.scene = Scene::default();
                self.selected = None;
                self.form.slots = [None; 3];
                self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
            }
            if ui.button("JSON…").clicked() {
                let s = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                self.json = Some((s, None));
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Эпюр: перетаскивайте проекции точек, заданных координатами; \
                 тяните фон для сдвига, колесо — масштаб, двойной щелчок — сброс.",
            )
            .small()
            .weak(),
        );
    }

    fn json_window(&mut self, ctx: &egui::Context) {
        let Some((text, err)) = &mut self.json else { return };
        let mut open = true;
        let mut load = None;
        egui::Window::new("Сцена в формате JSON")
            .open(&mut open)
            .default_size([420.0, 420.0])
            .show(ctx, |ui| {
                ui.label("Скопируйте текст, чтобы сохранить сцену, или вставьте свой и нажмите «Загрузить».");
                if ui.button("Загрузить").clicked() {
                    match serde_json::from_str::<Scene>(text) {
                        Ok(s) => load = Some(s),
                        Err(e) => *err = Some(e.to_string()),
                    }
                }
                if let Some(e) = err {
                    ui.colored_label(Color32::from_rgb(200, 40, 40), e.as_str());
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
            });
        if let Some(mut s) = load {
            s.next_id = s.objects.iter().map(|o| o.id + 1).max().unwrap_or(0).max(s.next_id);
            self.scene = s;
            self.selected = None;
            self.form.slots = [None; 3];
            self.json = None;
        } else if !open {
            self.json = None;
        }
    }
}

impl eframe::App for DgApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // удаление выбранного клавишей Delete
        let ctx = ui.ctx().clone();
        if ctx.memory(|m| m.focused().is_none())
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
            && let Some(id) = self.selected.take()
        {
            self.scene.remove_cascade(id);
            self.form.slots = [None; 3];
        }

        let geo = self.scene.evaluate();

        egui::Panel::left("side")
            .resizable(true)
            .default_size(330.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side_panel(ui, &geo));
            });

        // после панели сцена могла измениться
        let geo = self.scene.evaluate();
        let bx = work_box(&geo);

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let (r2d, r3d) = if rect.width() >= rect.height() * 1.1 {
                let mid = rect.center().x;
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(mid - 1.0, rect.max.y)),
                    egui::Rect::from_min_max(egui::pos2(mid + 1.0, rect.min.y), rect.max),
                )
            } else {
                let mid = rect.center().y;
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, mid - 1.0)),
                    egui::Rect::from_min_max(egui::pos2(rect.min.x, mid + 1.0), rect.max),
                )
            };
            ui.painter().rect_filled(rect, 0.0, Color32::from_gray(180));
            let sel = self.selected;
            let p2 = self
                .view2d
                .show(ui, r2d, &mut self.scene, &geo, &bx, &self.settings, sel);
            let p3 = self
                .view3d
                .show(ui, r3d, &self.scene, &geo, &bx, &self.settings, sel);
            if let Some(p) = p2.or(p3) {
                self.handle_pick(p);
            }
        });

        self.json_window(&ctx);
    }
}

/// Уравнение плоскости в виде «a·x + b·y + c·z = d» с нормалью, приведённой к
/// удобному масштабу (наибольший коэффициент по модулю = 1).
fn plane_equation(pl: &crate::geom::Plane3) -> String {
    let n = pl.n;
    let k = n.x.abs().max(n.y.abs()).max(n.z.abs());
    let (a, b, c, d) = (n.x / k, n.y / k, n.z / k, pl.d / k);
    let mut out = String::new();
    for (coef, var) in [(a, "x"), (b, "y"), (c, "z")] {
        if coef.abs() < 1e-9 {
            continue;
        }
        let sign = if coef < 0.0 { "−" } else if out.is_empty() { "" } else { "+" };
        let mag = coef.abs();
        let m = if (mag - 1.0).abs() < 1e-9 { String::new() } else { format!("{}·", fmt(mag)) };
        if out.is_empty() {
            out.push_str(&format!("{sign}{m}{var}"));
        } else {
            out.push_str(&format!(" {sign} {m}{var}"));
        }
    }
    format!("{out} = {}", fmt(d))
}
