//! Главное окно приложения: панель инструментов сверху, панель свойств слева,
//! два вьюпорта (эпюр и 3D).

use crate::common::*;
use crate::constraints::{self, CKind, ProjPlane};
use crate::geom::V3;
use crate::scene::*;
use crate::view2d::{Click2D, Proj, View2D};
use crate::view3d::View3D;
use egui::{Color32, RichText};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Инструменты

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    Select,
    PointXYZ,
    PointLL,
    PointLP,
    Segment,
    Line,
    LinePP,
    Plane,
    CParallel,
    CPerp,
    CIncident,
    CDistance,
    CLength,
    CAngle,
    CAngleProj,
    CFix,
}

impl Tool {
    const BUILD: [Tool; 8] = [
        Tool::Select,
        Tool::PointXYZ,
        Tool::Segment,
        Tool::Line,
        Tool::Plane,
        Tool::PointLL,
        Tool::PointLP,
        Tool::LinePP,
    ];
    const CONSTR: [Tool; 8] = [
        Tool::CParallel,
        Tool::CPerp,
        Tool::CIncident,
        Tool::CDistance,
        Tool::CLength,
        Tool::CAngle,
        Tool::CAngleProj,
        Tool::CFix,
    ];

    /// Подпись на кнопке панели инструментов.
    fn button(self) -> &'static str {
        match self {
            Tool::Select => "↖ Выбор",
            Tool::PointXYZ => "• Точка",
            Tool::PointLL => "× a∩b",
            Tool::PointLP => "⊙ a∩α",
            Tool::Segment => "— Отрезок",
            Tool::Line => "╱ Прямая",
            Tool::LinePP => "∩ α∩β",
            Tool::Plane => "▱ Плоскость",
            Tool::CParallel => "∥",
            Tool::CPerp => "⊥",
            Tool::CIncident => "∈",
            Tool::CDistance => "↔ Размер",
            Tool::CLength => "|AB| Длина",
            Tool::CAngle => "∠ Угол",
            Tool::CAngleProj => "∠П Наклон",
            Tool::CFix => "⚓ Фикс.",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Tool::Select => "Выбор и перемещение",
            Tool::PointXYZ => "Точка (по координатам или щелчками на эпюре)",
            Tool::PointLL => "Точка пересечения двух прямых",
            Tool::PointLP => "Точка пересечения прямой и плоскости",
            Tool::Segment => "Отрезок по двум точкам",
            Tool::Line => "Прямая через две точки",
            Tool::LinePP => "Прямая пересечения двух плоскостей",
            Tool::Plane => "Плоскость",
            Tool::CParallel => "Параллельность (прямые, плоскости)",
            Tool::CPerp => "Перпендикулярность (прямые, плоскости)",
            Tool::CIncident => "Принадлежность точки прямой или плоскости",
            Tool::CDistance => "Линейный размер: расстояние от точки до точки, прямой или плоскости",
            Tool::CLength => "Длина отрезка (натуральная величина)",
            Tool::CAngle => "Угол между отрезками, прямыми, плоскостями",
            Tool::CAngleProj => "Угол наклона прямой/плоскости к плоскости проекций",
            Tool::CFix => "Закрепить точку (решатель её не двигает)",
        }
    }

    fn is_constraint(self) -> bool {
        Tool::CONSTR.contains(&self)
    }

    fn has_value(self) -> bool {
        matches!(
            self,
            Tool::CDistance | Tool::CLength | Tool::CAngle | Tool::CAngleProj
        )
    }

    fn result_kind(self) -> Kind {
        match self {
            Tool::Segment | Tool::Line | Tool::LinePP => Kind::Linear,
            Tool::Plane => Kind::Plane,
            _ => Kind::Point,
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

const P: &[Kind] = &[Kind::Point];
const LN: &[Kind] = &[Kind::Linear];
const PL: &[Kind] = &[Kind::Plane];
const DIR: &[Kind] = &[Kind::Linear, Kind::Plane];
const ANY: &[Kind] = &[Kind::Point, Kind::Linear, Kind::Plane];

type Slot = (&'static str, &'static [Kind]);

enum Built {
    Obj(Def),
    Con(CKind),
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
    /// Задать значение размера вручную (иначе берётся текущее).
    use_value: bool,
    value: f64,
    proj_plane: Option<ProjPlane>,
    /// Первая указанная на эпюре проекция строящейся точки.
    pending: Option<(Proj, f64, f64)>,
    message: Option<(bool, String)>,
}

impl Form {
    fn slot_spec(&self) -> Vec<Slot> {
        match self.tool {
            Tool::Select | Tool::PointXYZ => vec![],
            Tool::PointLL => vec![("прямую 1", LN), ("прямую 2", LN)],
            Tool::PointLP => vec![("прямую", LN), ("плоскость", PL)],
            Tool::Segment | Tool::Line => vec![("точку 1", P), ("точку 2", P)],
            Tool::LinePP => vec![("плоскость 1", PL), ("плоскость 2", PL)],
            Tool::Plane => match self.plane_mode {
                PlaneMode::ThreePoints => vec![("точку 1", P), ("точку 2", P), ("точку 3", P)],
                PlaneMode::PointLine => vec![("точку", P), ("прямую", LN)],
                PlaneMode::TwoLines => vec![("прямую 1", LN), ("прямую 2", LN)],
                PlaneMode::Level => vec![],
                PlaneMode::Projecting => vec![("прямую", LN)],
                PlaneMode::Perp => vec![("точку", P), ("прямую", LN)],
                PlaneMode::Parallel => vec![("точку", P), ("плоскость", PL)],
            },
            Tool::CParallel | Tool::CPerp | Tool::CAngle => {
                vec![("прямую/плоскость 1", DIR), ("прямую/плоскость 2", DIR)]
            }
            Tool::CIncident => vec![("точку", P), ("прямую или плоскость", DIR)],
            Tool::CDistance => vec![("точку", P), ("точку, прямую или плоскость", ANY)],
            Tool::CLength => vec![("отрезок", LN)],
            Tool::CAngleProj => vec![("прямую или плоскость", DIR)],
            Tool::CFix => vec![("точку", P)],
        }
    }

    fn reset_input(&mut self) {
        self.slots = [None; 3];
        self.pending = None;
    }

    fn build(&self) -> Result<Built, String> {
        let spec = self.slot_spec();
        let mut ids = Vec::new();
        for (i, (label, _)) in spec.iter().enumerate() {
            ids.push(self.slots[i].ok_or_else(|| format!("Укажите {label}"))?);
        }
        for i in 0..ids.len() {
            for j in i + 1..ids.len() {
                if ids[i] == ids[j] {
                    return Err("Выбраны одинаковые объекты".into());
                }
            }
        }
        let [x, y, z] = self.xyz;
        let v = self.value;
        Ok(match self.tool {
            Tool::Select => return Err("Выберите инструмент".into()),
            Tool::PointXYZ => Built::Obj(Def::Point { p: V3::new(x, y, z) }),
            Tool::PointLL => Built::Obj(Def::PointLL { a: ids[0], b: ids[1] }),
            Tool::PointLP => Built::Obj(Def::PointLP { line: ids[0], plane: ids[1] }),
            Tool::Segment => Built::Obj(Def::Segment { a: ids[0], b: ids[1] }),
            Tool::Line => Built::Obj(Def::Line { a: ids[0], b: ids[1] }),
            Tool::LinePP => Built::Obj(Def::LinePP { a: ids[0], b: ids[1] }),
            Tool::Plane => Built::Obj(match self.plane_mode {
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
            }),
            Tool::CParallel => Built::Con(CKind::Parallel { a: ids[0], b: ids[1] }),
            Tool::CPerp => Built::Con(CKind::Perp { a: ids[0], b: ids[1] }),
            Tool::CIncident => Built::Con(CKind::Incident { p: ids[0], obj: ids[1] }),
            Tool::CDistance => Built::Con(CKind::Distance { a: ids[0], b: ids[1], value: v }),
            Tool::CLength => Built::Con(CKind::Length { seg: ids[0], value: v }),
            Tool::CAngle => Built::Con(CKind::Angle { a: ids[0], b: ids[1], value: v }),
            Tool::CAngleProj => Built::Con(CKind::AngleProj {
                a: ids[0],
                plane: self.proj_plane.unwrap_or(ProjPlane::P1),
                value: v,
            }),
            Tool::CFix => Built::Con(CKind::Fix { p: ids[0] }),
        })
    }

    /// Щелчок по объекту заполняет первый подходящий пустой слот.
    fn offer(&mut self, id: Id, kind: Kind) -> bool {
        let spec = self.slot_spec();
        if self.slots[..spec.len()].contains(&Some(id)) {
            return false;
        }
        for (i, (_, k)) in spec.iter().enumerate() {
            if k.contains(&kind) && self.slots[i].is_none() {
                self.slots[i] = Some(id);
                return true;
            }
        }
        false
    }

    fn complete(&self) -> bool {
        let n = self.slot_spec().len();
        n > 0 && self.slots[..n].iter().all(|s| s.is_some())
    }

    /// Подсказка: что сделать дальше.
    fn hint(&self, scene: &Scene) -> String {
        match self.tool {
            Tool::Select => {
                return "Щёлкните объект, чтобы выбрать. Проекции точек на эпюре можно перетаскивать."
                    .into();
            }
            Tool::PointXYZ => {
                return match self.pending {
                    None => "Щёлкните на эпюре первую проекцию точки (П₂, П₁ или П₃). \
                             Щелчок по проекции прямой — точка на прямой."
                        .into(),
                    Some(_) => "Теперь щёлкните вторую проекцию на линии связи (Esc — отмена).".into(),
                };
            }
            Tool::Plane if self.plane_mode == PlaneMode::Level => {
                return "Задайте вид и значение c слева и нажмите «Создать».".into();
            }
            _ => {}
        }
        let spec = self.slot_spec();
        let done: Vec<String> = self.slots[..spec.len()]
            .iter()
            .flatten()
            .filter_map(|id| scene.get(*id).map(|o| o.name.clone()))
            .collect();
        let next = spec
            .iter()
            .enumerate()
            .find(|(i, _)| self.slots[*i].is_none())
            .map(|(_, s)| s.0);
        let mut s = match next {
            Some(n) => format!("Укажите {n} (щелчком на эпюре или в 3D)"),
            None => "Готово".into(),
        };
        if !done.is_empty() {
            s += &format!("   ·   выбрано: {}", done.join(", "));
        }
        s
    }
}

// ---------------------------------------------------------------------------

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
    selected_c: Option<Id>,
    #[serde(skip)]
    json: Option<(String, Option<String>)>,
    /// Нужно запустить решатель ограничений.
    #[serde(skip)]
    dirty: bool,
    /// Координаты, которые решатель не должен трогать (перетаскиваемая точка).
    #[serde(skip)]
    lock: Option<(Id, [bool; 3])>,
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
            selected_c: None,
            json: None,
            dirty: true,
            lock: None,
        }
    }
}

fn red() -> Color32 {
    BAD_COLOR
}

impl DgApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let mut app: DgApp = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        app.form.name = app.scene.suggest_name(Kind::Point);
        app.dirty = true;
        app
    }

    fn set_tool(&mut self, t: Tool) {
        if self.form.tool != t {
            self.form.tool = t;
            self.form.reset_input();
            self.form.message = None;
            self.form.name = self.scene.suggest_name(t.result_kind());
        }
    }

    fn load_scene(&mut self, s: Scene) {
        self.scene = s;
        self.selected = None;
        self.selected_c = None;
        self.form.reset_input();
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        self.dirty = true;
        self.view2d.reset();
        let g = self.scene.evaluate();
        self.view3d.fit(&work_box(&g));
    }

    fn delete_object(&mut self, id: Id) {
        self.scene.remove_cascade(id);
        self.selected = None;
        self.form.reset_input();
        self.dirty = true;
    }

    /// Создать объект или ограничение по заполненной форме.
    fn create(&mut self) {
        let built = match self.form.build() {
            Ok(b) => b,
            Err(e) => {
                self.form.message = Some((false, e));
                return;
            }
        };
        match built {
            Built::Obj(def) => {
                let kind = def.kind();
                let id = self.scene.add(self.form.name.clone(), def);
                let name = self.scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
                let g = self.scene.evaluate();
                self.form.message = Some(match g.get(&id) {
                    Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
                    _ => (true, format!("Создан объект {name}")),
                });
                self.selected = Some(id);
                self.form.name = self.scene.suggest_name(kind);
            }
            Built::Con(mut kind) => {
                if let Err(e) = constraints::validate(&kind, &self.scene) {
                    self.form.message = Some((false, e));
                    self.form.reset_input();
                    return;
                }
                if !self.form.use_value {
                    let g = self.scene.evaluate();
                    if let (Some(m), Some(v)) = (constraints::measure(&kind, &g), kind.value_mut()) {
                        *v = (m * 100.0).round() / 100.0;
                    }
                }
                let text = constraints::describe(&kind, &self.scene);
                let id = self.scene.add_constraint(kind);
                self.selected_c = Some(id);
                self.dirty = true;
                self.form.message = Some((true, format!("Ограничение: {text}")));
            }
        }
        self.form.reset_input();
    }

    fn handle_pick(&mut self, picked: Option<Id>) {
        self.selected = picked;
        if self.form.tool == Tool::Select {
            return;
        }
        if let Some(id) = picked
            && let Some(o) = self.scene.get(id)
        {
            let k = o.def.kind();
            if self.form.offer(id, k) && self.form.complete() {
                self.create();
            }
        }
    }

    /// Щелчок на эпюре.
    fn handle_click_2d(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        if self.form.tool != Tool::PointXYZ {
            self.handle_pick(c.obj);
            return;
        }
        // точка на прямой: щелчок по проекции прямой
        if let Some(id) = c.obj
            && let Some(o) = self.scene.get(id)
        {
            match o.def.kind() {
                Kind::Point => {
                    self.selected = Some(id);
                    return;
                }
                Kind::Linear => {
                    if let Some(p) = geo.get(&id).and_then(|g| g.as_line()).and_then(|l| {
                        point_on_line_from_projection(l, c.proj, c.raw)
                    }) {
                        let snap = |v: f64| (v * 100.0).round() / 100.0;
                        let p = V3::new(snap(p.x), snap(p.y), snap(p.z));
                        let pid = self.scene.add(self.form.name.clone(), Def::Point { p });
                        self.scene.add_constraint(CKind::Incident { p: pid, obj: id });
                        let (pn, ln) = (
                            self.scene.get(pid).map(|o| o.name.clone()).unwrap_or_default(),
                            o_name(&self.scene, id),
                        );
                        self.form.message = Some((true, format!("Точка {pn} ∈ {ln}")));
                        self.form.name = self.scene.suggest_name(Kind::Point);
                        self.form.pending = None;
                        self.selected = Some(pid);
                        self.dirty = true;
                        return;
                    }
                }
                Kind::Plane => {}
            }
        }
        let (a, b) = c.uv;
        let Some((pp, pa, pb)) = self.form.pending else {
            self.form.pending = Some((c.proj, a, b));
            return;
        };
        use Proj::*;
        let xyz = match (pp, c.proj) {
            (V, H) => Some((pa, b, pb)),
            (H, V) => Some((pa, pb, b)),
            (V, W) => Some((pa, a, pb)),
            (W, V) => Some((a, pa, pb)),
            (H, W) => Some((pa, pb, b)),
            (W, H) => Some((a, pa, pb)),
            _ => None,
        };
        match xyz {
            Some((x, y, z)) => {
                let id = self.scene.add(self.form.name.clone(), Def::Point { p: V3::new(x, y, z) });
                let n = o_name(&self.scene, id);
                self.form.message = Some((
                    true,
                    format!("Точка {n} ({}; {}; {})", fmt(x), fmt(y), fmt(z)),
                ));
                self.form.name = self.scene.suggest_name(Kind::Point);
                self.form.pending = None;
                self.selected = Some(id);
            }
            None => self.form.pending = Some((c.proj, a, b)),
        }
    }

    // -----------------------------------------------------------------------
    // Панель инструментов

    fn toolbar(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("Построения:").weak());
            for t in Tool::BUILD {
                let b = ui
                    .selectable_label(self.form.tool == t, RichText::new(t.button()).size(14.0))
                    .on_hover_text(t.title());
                if b.clicked() {
                    self.set_tool(t);
                }
            }
            ui.separator();
            ui.label(RichText::new("Ограничения:").weak());
            for t in Tool::CONSTR {
                let b = ui
                    .selectable_label(self.form.tool == t, RichText::new(t.button()).size(14.0))
                    .on_hover_text(t.title());
                if b.clicked() {
                    self.set_tool(t);
                }
            }
            ui.separator();
            // состояние решателя
            let total = self.scene.constraints.iter().filter(|c| c.enabled).count();
            let bad = self
                .scene
                .constraints
                .iter()
                .filter(|c| c.enabled)
                .filter(|c| {
                    constraints::error(&c.kind, geo).is_none_or(|e| e > constraints::SATISFIED)
                })
                .count();
            if total > 0 {
                if bad == 0 {
                    ui.colored_label(OK_COLOR, format!("✔ ограничений: {total}"));
                } else {
                    ui.colored_label(red(), format!("✖ не выполнено {bad} из {total}"))
                        .on_hover_text("Ограничения противоречат друг другу или геометрии");
                }
            }
        });
        // вторая строка: подсказка и параметры текущего инструмента
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.form.tool.title()).strong());
            if self.form.tool == Tool::Plane {
                let before = self.form.plane_mode;
                egui::ComboBox::from_id_salt("tb_plane_mode")
                    .selected_text(self.form.plane_mode.title())
                    .show_ui(ui, |ui| {
                        for m in PlaneMode::ALL {
                            ui.selectable_value(&mut self.form.plane_mode, m, m.title());
                        }
                    });
                if before != self.form.plane_mode {
                    self.form.reset_input();
                }
            }
            if self.form.tool == Tool::CAngleProj {
                let pp = self.form.proj_plane.get_or_insert(ProjPlane::P1);
                for p in [ProjPlane::P1, ProjPlane::P2, ProjPlane::P3] {
                    ui.radio_value(pp, p, p.name());
                }
            }
            if self.form.tool.has_value() {
                ui.checkbox(&mut self.form.use_value, "задать:");
                let suffix = if matches!(self.form.tool, Tool::CAngle | Tool::CAngleProj) {
                    "°"
                } else {
                    ""
                };
                ui.add_enabled(
                    self.form.use_value,
                    egui::DragValue::new(&mut self.form.value).speed(0.5).suffix(suffix),
                )
                .on_hover_text("Если не задано — берётся текущее измеренное значение");
            }
            ui.label(RichText::new(self.form.hint(&self.scene)).color(Color32::from_rgb(40, 90, 160)));
            if (self.form.pending.is_some() || self.form.slots.iter().any(|s| s.is_some()))
                && ui.small_button("Отмена").clicked()
            {
                self.form.reset_input();
            }
        });
        ui.add_space(2.0);
    }

    // -----------------------------------------------------------------------
    // Боковая панель

    fn side_panel(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.add_space(4.0);
        ui.heading("Начертательная геометрия");
        ui.label(RichText::new("эпюр Монжа + 3D").weak());
        ui.separator();

        self.form_section(ui);
        ui.separator();
        self.objects_section(ui, geo);
        self.properties_section(ui, geo);
        ui.separator();
        self.constraints_section(ui, geo);
        ui.separator();
        self.settings_section(ui);
    }

    fn form_section(&mut self, ui: &mut egui::Ui) {
        let tool = self.form.tool;
        ui.label(RichText::new("Параметры построения").strong());
        if tool == Tool::Select {
            ui.label(RichText::new("Выберите инструмент на панели сверху.").weak());
            return;
        }
        if tool.is_constraint() {
            ui.label(
                RichText::new("Укажите объекты щелчками на чертеже — ограничение создастся автоматически.")
                    .weak(),
            );
        }
        egui::Grid::new("form_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            if !tool.is_constraint() {
                ui.label("Имя");
                ui.add(egui::TextEdit::singleline(&mut self.form.name).desired_width(150.0));
                ui.end_row();
            }
            if tool == Tool::PointXYZ {
                for (i, c) in ["x", "y", "z"].iter().enumerate() {
                    ui.label(*c);
                    ui.add(egui::DragValue::new(&mut self.form.xyz[i]).speed(0.5));
                    ui.end_row();
                }
            }
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Level {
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
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Projecting {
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
            for (i, (label, kinds)) in spec.iter().enumerate() {
                ui.label(*label);
                let cur = self.form.slots[i]
                    .and_then(|id| self.scene.get(id))
                    .map(|o| o.name.clone())
                    .unwrap_or_else(|| "— выбрать —".into());
                egui::ComboBox::from_id_salt(("slot", i))
                    .width(150.0)
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for o in self.scene.objects.iter().filter(|o| kinds.contains(&o.def.kind())) {
                            let txt = format!("{}   {}", o.name, self.scene.describe(&o.def));
                            ui.selectable_value(&mut self.form.slots[i], Some(o.id), txt);
                        }
                    });
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.button(RichText::new("➕ Создать").strong()).clicked() {
                self.create();
            }
            if ui.button("Сбросить выбор").clicked() {
                self.form.reset_input();
                self.form.message = None;
            }
        });
        if let Some((ok, msg)) = &self.form.message {
            ui.colored_label(if *ok { OK_COLOR } else { red() }, msg);
        }
    }

    fn objects_section(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.label(RichText::new("Объекты").strong());
        let mut to_delete = None;
        let mut new_sel = None;
        egui::ScrollArea::vertical()
            .id_salt("objects")
            .max_height(220.0)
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
                            txt = txt.color(red());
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
            self.delete_object(id);
        }
    }

    fn properties_section(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        let Some(id) = self.selected else { return };
        let Some(obj) = self.scene.get(id) else { return };
        ui.separator();
        let desc = self.scene.describe(&obj.def);
        let deps = self.scene.dependents(id).len() - 1;
        let o = self.scene.get_mut(id).unwrap();
        let mut changed = false;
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
                        changed |= ui.add(egui::DragValue::new(v).speed(0.5)).changed();
                        ui.end_row();
                    }
                }
                Def::PlaneLevel { value, .. } => {
                    ui.label("c");
                    changed |= ui.add(egui::DragValue::new(value).speed(0.5)).changed();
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
                    let d = *b - *a;
                    ui.label("Длина");
                    ui.label(fmt(d.len()));
                    ui.end_row();
                    ui.label("Наклон к П₁, П₂");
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
                }
                Some(Geo::Invalid(e)) => {
                    ui.label("Ошибка");
                    ui.colored_label(red(), e);
                    ui.end_row();
                }
                _ => {}
            }
        });
        if changed {
            self.dirty = true;
            self.lock = Some((id, [true; 3]));
        }
        ui.horizontal(|ui| {
            let lbl = if deps > 0 {
                format!("Удалить (и {deps} зависимых)")
            } else {
                "Удалить".to_string()
            };
            if ui.button(lbl).clicked() {
                self.delete_object(id);
            }
            if matches!(self.scene.get(id).map(|o| &o.def), Some(Def::Point { .. })) {
                let fixed = self
                    .scene
                    .constraints
                    .iter()
                    .any(|c| c.kind == CKind::Fix { p: id });
                if !fixed && ui.button("⚓ Закрепить").clicked() {
                    self.scene.add_constraint(CKind::Fix { p: id });
                }
            }
        });
    }

    fn constraints_section(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.label(RichText::new("Ограничения").strong());
        if self.scene.constraints.is_empty() {
            ui.label(
                RichText::new("Нет. Добавьте их инструментами ∥ ⊥ ∈ ↔ |AB| ∠ на панели сверху.")
                    .weak(),
            );
            return;
        }
        let mut delete = None;
        let mut changed = false;
        let mut sel = None;
        let descs: Vec<String> = self
            .scene
            .constraints
            .iter()
            .map(|c| {
                let mut k = c.kind.clone();
                if let Some(v) = k.value_mut() {
                    *v = f64::NAN; // значение показывается в отдельном поле
                }
                let s = constraints::describe(&k, &self.scene);
                s.trim_end_matches("NaN°").trim_end_matches("NaN").trim_end().to_string()
            })
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("constraints")
            .max_height(200.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (c, desc) in self.scene.constraints.iter_mut().zip(descs) {
                    let err = constraints::error(&c.kind, geo);
                    let ok = err.is_some_and(|e| e <= constraints::SATISFIED);
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut c.enabled, "").changed();
                        let (mark, col) = if !c.enabled {
                            ("○", Color32::GRAY)
                        } else if ok {
                            ("✔", OK_COLOR)
                        } else {
                            ("✖", red())
                        };
                        ui.colored_label(col, mark).on_hover_text(match err {
                            Some(e) => format!("невязка {}", fmt(e)),
                            None => "геометрия не определена".into(),
                        });
                        if ui
                            .selectable_label(self.selected_c == Some(c.id), desc)
                            .clicked()
                        {
                            sel = Some(c.id);
                        }
                        let angle = c.kind.is_angle();
                        if let Some(v) = c.kind.value_mut() {
                            let mut dv = egui::DragValue::new(v).speed(0.25);
                            if angle {
                                dv = dv.suffix("°").range(0.0..=180.0);
                            } else {
                                dv = dv.range(0.0..=f64::INFINITY);
                            }
                            changed |= ui.add(dv).changed();
                        }
                        if ui.small_button("✖").on_hover_text("Удалить ограничение").clicked() {
                            delete = Some(c.id);
                        }
                    });
                }
            });
        if let Some(id) = sel {
            self.selected_c = if self.selected_c == Some(id) { None } else { Some(id) };
        }
        if let Some(id) = delete {
            self.scene.constraints.retain(|c| c.id != id);
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
        ui.horizontal(|ui| {
            if ui.button("Пересчитать").clicked() {
                self.dirty = true;
            }
            if ui.button("Удалить все").clicked() {
                self.scene.constraints.clear();
            }
        });
    }

    fn settings_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(RichText::new("Отображение").strong())
            .default_open(false)
            .show(ui, |ui| {
                let s = &mut self.settings;
                ui.checkbox(&mut s.show_p3, "Профильная плоскость П₃");
                ui.checkbox(&mut s.show_links, "Линии связи на эпюре");
                ui.checkbox(&mut s.show_traces, "Следы плоскостей");
                ui.checkbox(&mut s.show_3d_projections, "Проекции объектов в 3D");
                ui.checkbox(&mut s.show_hidden, "Невидимые линии в 3D (пунктир)");
                ui.checkbox(&mut s.show_labels, "Подписи");
                ui.checkbox(&mut s.show_constraints, "Значки ограничений");
                ui.checkbox(&mut s.show_grid, "Сетка на эпюре");
                ui.horizontal(|ui| {
                    ui.label("Шаг привязки:");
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
                self.load_scene(Scene::demo());
            }
            if ui.button("Пример с ограничениями").clicked() {
                self.load_scene(Scene::demo_constraints());
            }
            if ui.button("Очистить").clicked() {
                self.load_scene(Scene::default());
            }
            if ui.button("JSON…").clicked() {
                let s = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                self.json = Some((s, None));
            }
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Эпюр: тяните фон для сдвига, колесо — масштаб, двойной щелчок — вписать. \
                 Esc — отмена построения, Delete — удалить выбранное.",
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
                    ui.colored_label(red(), e.as_str());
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
            let max_c = s.constraints.iter().map(|c| c.id + 1).max().unwrap_or(0);
            s.next_id = s
                .objects
                .iter()
                .map(|o| o.id + 1)
                .max()
                .unwrap_or(0)
                .max(max_c)
                .max(s.next_id);
            self.load_scene(s);
            self.json = None;
        } else if !open {
            self.json = None;
        }
    }

    fn overlay(&self, geo: &HashMap<Id, Geo>, bx: &crate::geom::Aabb) -> Overlay {
        let mut ov = Overlay {
            pending: self.form.pending,
            notes: Vec::new(),
            placing: self.form.tool == Tool::PointXYZ,
        };
        if self.settings.show_constraints {
            for c in self.scene.constraints.iter().filter(|c| c.enabled) {
                if let Some(at) = constraints::anchor(&c.kind, geo, bx) {
                    ov.notes.push(Note {
                        at,
                        text: constraints::glyph(&c.kind),
                        ok: constraints::error(&c.kind, geo)
                            .is_some_and(|e| e <= constraints::SATISFIED),
                        selected: self.selected_c == Some(c.id),
                    });
                }
            }
        }
        ov
    }
}

fn o_name(scene: &Scene, id: Id) -> String {
    scene.get(id).map(|o| o.name.clone()).unwrap_or_default()
}

/// Точка прямой, проекция которой ближе всего к указанной точке поля эпюра.
fn point_on_line_from_projection(l: crate::geom::Line3, pr: Proj, uv: (f64, f64)) -> Option<V3> {
    let f = |v: V3| match pr {
        Proj::H => (v.x, v.y),
        Proj::V => (v.x, v.z),
        Proj::W => (v.y, v.z),
    };
    let (pu, pv) = f(l.p);
    let (du, dv) = f(l.d);
    let dd = du * du + dv * dv;
    if dd < 1e-12 * l.d.dot(l.d) {
        return None; // прямая проецирующая на это поле
    }
    let t = ((uv.0 - pu) * du + (uv.1 - pv) * dv) / dd;
    Some(l.p + l.d * t)
}

impl eframe::App for DgApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let no_focus = ctx.memory(|m| m.focused().is_none());
        if no_focus && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            if let Some(cid) = self.selected_c.take() {
                self.scene.constraints.retain(|c| c.id != cid);
                self.dirty = true;
            } else if let Some(id) = self.selected.take() {
                self.delete_object(id);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.form.pending.is_some() || self.form.slots.iter().any(|s| s.is_some()) {
                self.form.reset_input();
            } else {
                self.set_tool(Tool::Select);
            }
        }

        // решатель ограничений
        if self.dirty {
            let locks: Vec<_> = self.lock.into_iter().collect();
            constraints::solve(&mut self.scene, &locks);
            self.dirty = false;
            if self.view2d.dragging().is_none() {
                self.lock = None;
            }
        }

        let geo = self.scene.evaluate();

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, &geo));

        egui::Panel::left("side")
            .resizable(true)
            .default_size(340.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side_panel(ui, &geo));
            });

        // после панелей сцена могла измениться
        let geo = self.scene.evaluate();
        let bx = work_box(&geo);
        let overlay = self.overlay(&geo, &bx);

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
            let out2 = self.view2d.show(
                ui,
                r2d,
                &mut self.scene,
                &geo,
                &bx,
                &self.settings,
                sel,
                &overlay,
            );
            let p3 = self
                .view3d
                .show(ui, r3d, &self.scene, &geo, &bx, &self.settings, sel, &overlay);
            if let Some((id, pr)) = out2.moved {
                let mask = match pr {
                    Proj::H => [true, true, false],
                    Proj::V => [true, false, true],
                    Proj::W => [false, true, true],
                };
                self.lock = Some((id, mask));
                self.dirty = true;
            }
            if let Some(c) = out2.click {
                self.handle_click_2d(c, &geo);
            } else if let Some(p) = p3 {
                self.handle_pick(p);
            }
        });

        if self.dirty {
            ctx.request_repaint();
        }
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
