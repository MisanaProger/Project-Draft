//! Главное окно. Компоновка по образцу Onshape:
//! * сверху — строка меню и панель инструментов из иконок (построения | размер и
//!   ограничения);
//! * слева — дерево построений (объекты и ограничения);
//! * в левом верхнем углу графической области — плавающий диалог активной
//!   операции (параметры, выбранные объекты, ✓ / ✗);
//! * внизу — строка состояния с подсказкой.

use crate::common::*;
use crate::constraints::{self, CKind};
use crate::geom::{Proj, V3};
use crate::icons::{self, Icon};
use crate::scene::*;
use crate::view2d::{Click2D, View2D};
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
    Point,
    Segment,
    Line,
    Plane,
    PointLL,
    PointLP,
    LinePP,
    Dimension,
    Coincident,
    Parallel,
    Perp,
    Horizontal,
    Vertical,
    Equal,
    Fix,
}

impl Tool {
    /// Группы панели инструментов (разделяются чертой, как в Onshape).
    const GROUPS: [&'static [Tool]; 4] = [
        &[Tool::Select],
        &[Tool::Point, Tool::Segment, Tool::Line, Tool::Plane],
        &[Tool::PointLL, Tool::PointLP, Tool::LinePP],
        &[
            Tool::Dimension,
            Tool::Coincident,
            Tool::Parallel,
            Tool::Horizontal,
            Tool::Vertical,
            Tool::Perp,
            Tool::Equal,
            Tool::Fix,
        ],
    ];

    fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Point => Icon::Point,
            Tool::Segment => Icon::Segment,
            Tool::Line => Icon::Line,
            Tool::Plane => Icon::Plane,
            Tool::PointLL => Icon::LineLine,
            Tool::PointLP => Icon::LinePlane,
            Tool::LinePP => Icon::PlanePlane,
            Tool::Dimension => Icon::Dimension,
            Tool::Coincident => Icon::Coincident,
            Tool::Parallel => Icon::Parallel,
            Tool::Perp => Icon::Perp,
            Tool::Horizontal => Icon::Horizontal,
            Tool::Vertical => Icon::Vertical,
            Tool::Equal => Icon::Equal,
            Tool::Fix => Icon::Fix,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Tool::Select => "Выбор",
            Tool::Point => "Точка",
            Tool::Segment => "Отрезок",
            Tool::Line => "Прямая",
            Tool::Plane => "Плоскость",
            Tool::PointLL => "Пересечение прямых",
            Tool::PointLP => "Пересечение прямой и плоскости",
            Tool::LinePP => "Пересечение плоскостей",
            Tool::Dimension => "Размер",
            Tool::Coincident => "Совпадение / принадлежность",
            Tool::Parallel => "Параллельность",
            Tool::Perp => "Перпендикулярность",
            Tool::Horizontal => "Горизонтальность",
            Tool::Vertical => "Вертикальность",
            Tool::Equal => "Равенство",
            Tool::Fix => "Фиксация",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Tool::Select => "Выбор и перемещение (Esc). Проекции точек на эпюре можно перетаскивать.",
            Tool::Point => "Точка: по координатам или двумя щелчками на эпюре (П₂, затем П₁ на линии связи). \
                            Щелчок по проекции прямой — точка на прямой.",
            Tool::Segment => "Отрезок по двум точкам",
            Tool::Line => "Прямая через две точки",
            Tool::Plane => "Плоскость: по трём точкам, через прямую, уровня, проецирующая…",
            Tool::PointLL => "Точка пересечения двух прямых",
            Tool::PointLP => "Точка пересечения прямой и плоскости",
            Tool::LinePP => "Линия пересечения двух плоскостей",
            Tool::Dimension => "Размер в проекции: отрезок → длина проекции; две точки или точка и прямая → \
                                расстояние; две прямые → угол",
            Tool::Coincident => "Совпадение проекций двух точек или принадлежность проекции точки проекции прямой",
            Tool::Parallel => "Параллельность проекций двух прямых",
            Tool::Perp => "Перпендикулярность проекций двух прямых",
            Tool::Horizontal => "Проекция прямой (или двух точек) параллельна оси эпюра",
            Tool::Vertical => "Проекция прямой (или двух точек) по линии связи — перпендикулярна оси",
            Tool::Equal => "Равенство длин проекций двух отрезков",
            Tool::Fix => "Закрепить точку: решатель её не двигает",
        }
    }

    fn is_constraint(self) -> bool {
        Tool::GROUPS[3].contains(&self)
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

type Slot = (&'static str, &'static [Kind]);

/// Результат обработки выбранных для ограничения объектов.
enum Step {
    Wait,
    Done(CKind),
    Err(String),
}

#[derive(Default)]
struct Form {
    tool: Tool,
    plane_mode: PlaneMode,
    name: String,
    xyz: [f64; 3],
    /// Выбранные объекты (для построений — по слотам, для ограничений — по порядку).
    slots: Vec<Id>,
    axis: Option<Axis>,
    level: f64,
    proj: Option<ProjKind>,
    /// Поле эпюра для создаваемого ограничения.
    cproj: Option<Proj>,
    /// Первая указанная на эпюре проекция строящейся точки.
    pending: Option<(Proj, f64, f64)>,
    /// Последнее созданное размерное ограничение (его значение правится в диалоге).
    last_dim: Option<Id>,
    message: Option<(bool, String)>,
}

impl Form {
    fn slot_spec(&self) -> Vec<Slot> {
        match self.tool {
            Tool::PointLL => vec![("Прямая 1", LN), ("Прямая 2", LN)],
            Tool::PointLP => vec![("Прямая", LN), ("Плоскость", PL)],
            Tool::Segment | Tool::Line => vec![("Точка 1", P), ("Точка 2", P)],
            Tool::LinePP => vec![("Плоскость 1", PL), ("Плоскость 2", PL)],
            Tool::Plane => match self.plane_mode {
                PlaneMode::ThreePoints => vec![("Точка 1", P), ("Точка 2", P), ("Точка 3", P)],
                PlaneMode::PointLine => vec![("Точка", P), ("Прямая", LN)],
                PlaneMode::TwoLines => vec![("Прямая 1", LN), ("Прямая 2", LN)],
                PlaneMode::Level => vec![],
                PlaneMode::Projecting => vec![("Прямая", LN)],
                PlaneMode::Perp => vec![("Точка", P), ("Прямая", LN)],
                PlaneMode::Parallel => vec![("Точка", P), ("Плоскость", PL)],
            },
            _ => vec![],
        }
    }

    fn reset_input(&mut self) {
        self.slots.clear();
        self.pending = None;
        self.cproj = None;
    }

    fn busy(&self) -> bool {
        !self.slots.is_empty() || self.pending.is_some()
    }

    fn build_object(&self) -> Result<Def, String> {
        let spec = self.slot_spec();
        if self.slots.len() < spec.len() {
            return Err(format!("Укажите: {}", spec[self.slots.len()].0.to_lowercase()));
        }
        let ids = &self.slots;
        let [x, y, z] = self.xyz;
        Ok(match self.tool {
            Tool::Point => Def::Point { p: V3::new(x, y, z) },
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
            _ => return Err("Это не построение".into()),
        })
    }

    /// Разбор выбранных объектов для инструмента-ограничения.
    /// `finish` — пользователь подтвердил выбор (✓ или щелчок по пустому месту).
    fn constraint_step(&self, scene: &Scene, finish: bool) -> Step {
        use Kind::*;
        let k: Vec<(Id, Kind, bool)> = self
            .slots
            .iter()
            .filter_map(|id| {
                let o = scene.get(*id)?;
                Some((*id, o.def.kind(), matches!(o.def, Def::Segment { .. })))
            })
            .collect();
        if k.iter().any(|x| x.1 == Plane) {
            return Step::Err("Ограничения на эпюре задаются для точек и прямых".into());
        }
        let kinds: Vec<Kind> = k.iter().map(|x| x.1).collect();
        let id = |i: usize| k[i].0;
        match self.tool {
            Tool::Fix => match kinds[..] {
                [Point] => Step::Done(CKind::Fix { p: id(0) }),
                [] => Step::Wait,
                _ => Step::Err("Укажите точку".into()),
            },
            Tool::Dimension => match kinds[..] {
                [] | [Point] => Step::Wait,
                [Linear] if !finish => Step::Wait,
                [Linear] if k[0].2 => Step::Done(CKind::Length { seg: id(0), value: 0.0 }),
                [Linear] => Step::Err("Длину можно задать только отрезку".into()),
                [Point, Point] | [Point, Linear] => {
                    Step::Done(CKind::Distance { a: id(0), b: id(1), value: 0.0 })
                }
                [Linear, Point] => Step::Done(CKind::Distance { a: id(1), b: id(0), value: 0.0 }),
                [Linear, Linear] => Step::Done(CKind::Angle { a: id(0), b: id(1), value: 0.0 }),
                _ => Step::Err("Неподходящие объекты".into()),
            },
            Tool::Coincident => match kinds[..] {
                [] | [_] => Step::Wait,
                [Point, Point] | [Point, Linear] => Step::Done(CKind::Coincident { a: id(0), b: id(1) }),
                [Linear, Point] => Step::Done(CKind::Coincident { a: id(1), b: id(0) }),
                _ => Step::Err("Нужны точка и точка/прямая".into()),
            },
            Tool::Parallel | Tool::Perp | Tool::Equal => match kinds[..] {
                [] | [Linear] => Step::Wait,
                [Linear, Linear] => Step::Done(match self.tool {
                    Tool::Parallel => CKind::Parallel { a: id(0), b: id(1) },
                    Tool::Perp => CKind::Perp { a: id(0), b: id(1) },
                    _ => CKind::Equal { a: id(0), b: id(1) },
                }),
                _ => Step::Err("Укажите две прямые (отрезка)".into()),
            },
            Tool::Horizontal | Tool::Vertical => {
                let mk = |a: Id, b: Option<Id>| {
                    if self.tool == Tool::Horizontal {
                        CKind::Horizontal { a, b }
                    } else {
                        CKind::Vertical { a, b }
                    }
                };
                match kinds[..] {
                    [] | [Point] => Step::Wait,
                    [Linear] => Step::Done(mk(id(0), None)),
                    [Point, Point] => Step::Done(mk(id(0), Some(id(1)))),
                    _ => Step::Err("Укажите прямую или две точки".into()),
                }
            }
            _ => Step::Wait,
        }
    }

    /// Подсказка для строки состояния.
    fn hint(&self) -> String {
        let pr = self.cproj.map(|p| format!(" в поле {}", p.name())).unwrap_or_default();
        match self.tool {
            Tool::Select => "Щёлкните объект, чтобы выбрать; перетаскивайте проекции точек. \
                             Колесо — масштаб, перетаскивание фона — сдвиг."
                .into(),
            Tool::Point => match self.pending {
                None => "Щёлкните первую проекцию точки на эпюре (или введите координаты в диалоге). \
                         Щелчок по проекции прямой — точка на прямой."
                    .into(),
                Some((p, ..)) => format!(
                    "Первая проекция в поле {} задана. Щёлкните вторую на линии связи (Esc — отмена).",
                    p.name()
                ),
            },
            Tool::Plane if self.plane_mode == PlaneMode::Level => {
                "Задайте вид и значение в диалоге и нажмите ✓.".into()
            }
            Tool::Dimension => match self.slots.len() {
                0 => "Щёлкните проекцию отрезка, точки или прямой на эпюре.".into(),
                1 => format!(
                    "Щёлкните второй объект{pr} (угол/расстояние) или пустое место — длина проекции отрезка."
                ),
                _ => String::new(),
            },
            t if t.is_constraint() => {
                if self.slots.is_empty() {
                    format!("{}: щёлкните проекцию объекта на эпюре.", t.title())
                } else {
                    format!("{}: укажите второй объект{pr}.", t.title())
                }
            }
            _ => {
                let spec = self.slot_spec();
                match spec.get(self.slots.len()) {
                    Some((n, _)) => format!("Укажите: {} (щелчком на эпюре или в 3D).", n.to_lowercase()),
                    None => "Нажмите ✓".into(),
                }
            }
        }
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
    #[serde(skip)]
    renaming: Option<(Id, String)>,
    /// Нужно запустить решатель ограничений.
    #[serde(skip)]
    dirty: bool,
    /// Координаты, заданные пользователем (перетаскиванием или вводом).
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
            renaming: None,
            dirty: true,
            lock: None,
        }
    }
}

fn red() -> Color32 {
    BAD_COLOR
}

fn kind_icon(def: &Def) -> Icon {
    match def {
        Def::Point { .. } => Icon::Point,
        Def::PointLL { .. } => Icon::LineLine,
        Def::PointLP { .. } => Icon::LinePlane,
        Def::Segment { .. } => Icon::Segment,
        Def::Line { .. } => Icon::Line,
        Def::LinePP { .. } => Icon::PlanePlane,
        _ => Icon::Plane,
    }
}

fn constraint_icon(k: &CKind) -> Icon {
    match k {
        CKind::Fix { .. } => Icon::Fix,
        CKind::Coincident { .. } => Icon::Coincident,
        CKind::Parallel { .. } => Icon::Parallel,
        CKind::Perp { .. } => Icon::Perp,
        CKind::Horizontal { .. } => Icon::Horizontal,
        CKind::Vertical { .. } => Icon::Vertical,
        CKind::Equal { .. } => Icon::Equal,
        _ => Icon::Dimension,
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
        app.dirty = true;
        app
    }

    fn set_tool(&mut self, t: Tool) {
        if self.form.tool != t {
            self.form.tool = t;
            self.form.reset_input();
            self.form.message = None;
            self.form.last_dim = None;
            self.form.name = self.scene.suggest_name(t.result_kind());
        }
    }

    fn load_scene(&mut self, s: Scene) {
        self.scene = s;
        self.selected = None;
        self.selected_c = None;
        self.form.reset_input();
        self.form.last_dim = None;
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        self.dirty = true;
        self.view2d.reset();
        let g = self.scene.evaluate();
        self.view3d.fit(&work_box(&g));
    }

    fn delete_object(&mut self, id: Id) {
        self.scene.remove_cascade(id);
        if self.selected == Some(id) {
            self.selected = None;
        }
        self.form.reset_input();
        self.dirty = true;
    }

    fn create_object(&mut self) {
        let def = match self.form.build_object() {
            Ok(d) => d,
            Err(e) => {
                self.form.message = Some((false, e));
                return;
            }
        };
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
        self.form.reset_input();
    }

    fn create_constraint(&mut self, mut kind: CKind) {
        let proj = self.form.cproj.unwrap_or(Proj::V);
        self.form.reset_input();
        if let Err(e) = constraints::validate(&kind, &self.scene) {
            self.form.message = Some((false, e));
            return;
        }
        let g = self.scene.evaluate();
        if let (Some(m), Some(v)) = (constraints::measure(&kind, proj, &g), kind.value_mut()) {
            *v = (m * 100.0).round() / 100.0;
        }
        let has_value = kind.value().is_some();
        let id = self.scene.add_constraint(kind, proj);
        let text = self
            .scene
            .constraints
            .last()
            .map(|c| constraints::describe(c, &self.scene))
            .unwrap_or_default();
        self.selected_c = Some(id);
        self.form.last_dim = has_value.then_some(id);
        self.dirty = true;
        self.form.message = Some((true, text));
    }

    /// Ограничение: попытаться завершить ввод.
    fn advance_constraint(&mut self, finish: bool) {
        match self.form.constraint_step(&self.scene, finish) {
            Step::Wait => {
                if finish && !self.form.slots.is_empty() {
                    self.form.message = Some((false, "Выбрано недостаточно объектов".into()));
                }
            }
            Step::Done(k) => self.create_constraint(k),
            Step::Err(e) => {
                self.form.message = Some((false, e));
                self.form.reset_input();
            }
        }
    }

    /// Выбор объекта щелчком (`proj` — проекция, если щёлкнули на эпюре).
    fn handle_pick(&mut self, picked: Option<Id>, proj: Option<Proj>) {
        let tool = self.form.tool;
        if tool == Tool::Select {
            self.selected = picked;
            self.selected_c = None;
            return;
        }
        let Some(id) = picked else { return };
        let Some(kind) = self.scene.get(id).map(|o| o.def.kind()) else { return };
        if tool.is_constraint() {
            let Some(pr) = proj else {
                self.form.message = Some((false, "Ограничения задаются на эпюре — щёлкните проекцию".into()));
                return;
            };
            if self.form.slots.contains(&id) {
                return;
            }
            if self.form.cproj.is_none() {
                self.form.cproj = Some(pr);
            }
            self.form.slots.push(id);
            self.advance_constraint(false);
            return;
        }
        // построения: заполняем слоты по видам
        let spec = self.form.slot_spec();
        if let Some((_, kinds)) = spec.get(self.form.slots.len())
            && kinds.contains(&kind)
            && !self.form.slots.contains(&id)
        {
            self.form.slots.push(id);
            if self.form.slots.len() == spec.len() {
                self.create_object();
            }
        }
    }

    /// Щелчок на эпюре.
    fn handle_click_2d(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        if tool != Tool::Point {
            if c.obj.is_none() && tool == Tool::Dimension && !self.form.slots.is_empty() {
                self.advance_constraint(true);
                return;
            }
            self.handle_pick(c.obj, c.obj_proj);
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
                    let pr = c.obj_proj.unwrap_or(c.proj);
                    if let Some(p) = geo
                        .get(&id)
                        .and_then(|g| g.as_line())
                        .and_then(|l| point_on_line_from_projection(l, pr, c.raw))
                    {
                        let r = |v: f64| (v * 100.0).round() / 100.0;
                        let p = V3::new(r(p.x), r(p.y), r(p.z));
                        let pid = self.scene.add(self.form.name.clone(), Def::Point { p });
                        // точка принадлежит прямой, если её проекции лежат на проекциях прямой
                        self.scene.add_constraint(CKind::Coincident { a: pid, b: id }, Proj::H);
                        self.scene.add_constraint(CKind::Coincident { a: pid, b: id }, Proj::V);
                        let (pn, ln) = (o_name(&self.scene, pid), o_name(&self.scene, id));
                        self.form.message = Some((true, format!("Точка {pn} ∈ {ln} (в П₁ и П₂)")));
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
                self.form.message =
                    Some((true, format!("Точка {n} ({}; {}; {})", fmt(x), fmt(y), fmt(z))));
                self.form.name = self.scene.suggest_name(Kind::Point);
                self.form.pending = None;
                self.selected = Some(id);
            }
            None => self.form.pending = Some((c.proj, a, b)),
        }
    }

    // -----------------------------------------------------------------------
    // Строка меню

    fn menu_bar(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("НГ").strong().size(16.0).color(Color32::from_rgb(33, 118, 220)));
            ui.label(RichText::new("Начертательная геометрия").strong());
            ui.separator();
            ui.menu_button("Файл", |ui| {
                if ui.button("Пример: пересечение прямой с плоскостью").clicked() {
                    self.load_scene(Scene::demo());
                }
                if ui.button("Пример: ограничения на эпюре").clicked() {
                    self.load_scene(Scene::demo_constraints());
                }
                ui.separator();
                if ui.button("Новый (очистить)").clicked() {
                    self.load_scene(Scene::default());
                }
                if ui.button("Экспорт / импорт JSON…").clicked() {
                    let s = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                    self.json = Some((s, None));
                }
            });
            ui.menu_button("Вид", |ui| {
                let s = &mut self.settings;
                ui.checkbox(&mut s.show_p3, "Профильная плоскость П₃");
                ui.checkbox(&mut s.show_links, "Линии связи");
                ui.checkbox(&mut s.show_traces, "Следы плоскостей");
                ui.checkbox(&mut s.show_labels, "Подписи");
                ui.checkbox(&mut s.show_constraints, "Значки ограничений");
                ui.checkbox(&mut s.show_grid, "Сетка на эпюре");
                ui.separator();
                ui.checkbox(&mut s.show_3d_projections, "3D: проекции объектов");
                ui.checkbox(&mut s.show_hidden, "3D: невидимые линии пунктиром");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Шаг привязки:");
                    ui.add(egui::DragValue::new(&mut s.snap).speed(0.1).range(0.0..=50.0));
                });
                ui.separator();
                if ui.button("Вписать оба вида").clicked() {
                    self.view2d.reset();
                    let g = self.scene.evaluate();
                    self.view3d.fit(&work_box(&g));
                }
            });
            ui.menu_button("Справка", |ui| {
                ui.set_max_width(380.0);
                ui.label("Эпюр: колесо — масштаб, перетаскивание фона — сдвиг, двойной щелчок — вписать.");
                ui.label("3D: ЛКМ — вращение, ПКМ/Shift — сдвиг, колесо — масштаб.");
                ui.label("Esc — отмена / выход в режим выбора, Delete — удалить выбранное.");
                ui.separator();
                ui.label(
                    "Ограничения действуют в проекции, по которой вы щёлкнули: например, \
                     параллельность горизонтальных проекций A₁B₁ ∥ C₁D₁.",
                );
            });

            // справа — состояние решателя
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let total = self.scene.constraints.iter().filter(|c| c.enabled).count();
                let bad = self
                    .scene
                    .constraints
                    .iter()
                    .filter(|c| c.enabled)
                    .filter(|c| constraints::error(c, geo).is_none_or(|e| e > constraints::SATISFIED))
                    .count();
                if total > 0 {
                    if bad == 0 {
                        ui.colored_label(OK_COLOR, format!("✔ ограничения выполнены ({total})"));
                    } else {
                        ui.colored_label(red(), format!("✖ не выполнено {bad} из {total}"))
                            .on_hover_text("Ограничения противоречат друг другу или геометрии");
                    }
                }
            });
        });
    }

    // -----------------------------------------------------------------------
    // Панель инструментов

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (gi, group) in Tool::GROUPS.iter().enumerate() {
                if gi > 0 {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }
                for &t in group.iter() {
                    let tip = format!("{}\n{}", t.title(), t.tip());
                    if icons::button(ui, t.icon(), self.form.tool == t, &tip).clicked() {
                        if self.form.tool == t {
                            self.set_tool(Tool::Select);
                        } else {
                            self.set_tool(t);
                        }
                    }
                }
            }
        });
    }

    // -----------------------------------------------------------------------
    // Дерево построений (слева)

    fn feature_tree(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.add_space(4.0);
        ui.label(RichText::new("Дерево построений").strong());
        ui.add_space(2.0);
        let mut to_delete = None;
        let mut new_sel = None;
        let mut rename = None;
        for o in self.scene.objects.iter_mut() {
            let invalid = matches!(geo.get(&o.id), Some(Geo::Invalid(_)));
            let sel = self.selected == Some(o.id);
            let row = ui.horizontal(|ui| {
                icons::small(ui, kind_icon(&o.def));
                let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.0, color(o.color));
                let mut txt = RichText::new(&o.name).strong();
                if invalid {
                    txt = txt.color(red());
                } else if !o.visible {
                    txt = txt.weak();
                }
                let r = ui.selectable_label(sel, txt);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let eye = if o.visible { "👁" } else { "–" };
                    if ui
                        .add(egui::Button::new(eye).frame(false))
                        .on_hover_text(if o.visible { "Скрыть" } else { "Показать" })
                        .clicked()
                    {
                        o.visible = !o.visible;
                    }
                });
                r
            });
            let r = row.inner;
            if r.clicked() {
                new_sel = Some(o.id);
            }
            r.context_menu(|ui| {
                if ui.button("Переименовать").clicked() {
                    rename = Some((o.id, o.name.clone()));
                    ui.close();
                }
                if ui.button(if o.visible { "Скрыть" } else { "Показать" }).clicked() {
                    o.visible = !o.visible;
                    ui.close();
                }
                if ui.button("Удалить").clicked() {
                    to_delete = Some(o.id);
                    ui.close();
                }
            });
        }
        if let Some(id) = new_sel {
            if self.form.tool == Tool::Select || self.form.tool.is_constraint() {
                self.selected = Some(id);
                self.selected_c = None;
            } else {
                self.handle_pick(Some(id), None);
            }
        }
        if let Some(id) = to_delete {
            self.delete_object(id);
        }
        if rename.is_some() {
            self.renaming = rename;
        }

        ui.add_space(8.0);
        ui.separator();
        egui::CollapsingHeader::new(RichText::new(format!(
            "Ограничения ({})",
            self.scene.constraints.len()
        ))
        .strong())
        .default_open(true)
        .show(ui, |ui| self.constraint_list(ui, geo));
    }

    fn constraint_list(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        if self.scene.constraints.is_empty() {
            ui.label(RichText::new("Нет ограничений. Инструменты — на панели сверху, справа.").weak());
            return;
        }
        let mut delete = None;
        let mut sel = None;
        let mut changed = false;
        let rows: Vec<(Id, String, Option<f64>, CKind, bool)> = self
            .scene
            .constraints
            .iter()
            .map(|c| {
                (
                    c.id,
                    constraints::describe(c, &self.scene),
                    constraints::error(c, geo),
                    c.kind.clone(),
                    c.enabled,
                )
            })
            .collect();
        for (id, desc, err, kind, enabled) in rows {
            let ok = err.is_some_and(|e| e <= constraints::SATISFIED);
            let r = ui
                .horizontal(|ui| {
                    icons::small(ui, constraint_icon(&kind));
                    let col = if !enabled {
                        Color32::GRAY
                    } else if ok {
                        ui.visuals().text_color()
                    } else {
                        red()
                    };
                    ui.selectable_label(self.selected_c == Some(id), RichText::new(desc).color(col))
                        .on_hover_text(match err {
                            Some(_) if ok => "выполнено".to_string(),
                            Some(e) => format!("не выполнено, невязка {}", fmt(e)),
                            None => "геометрия не определена".into(),
                        })
                })
                .inner;
            if r.clicked() {
                sel = Some(id);
            }
            r.context_menu(|ui| {
                if ui.button(if enabled { "Отключить" } else { "Включить" }).clicked() {
                    if let Some(c) = self.scene.constraints.iter_mut().find(|c| c.id == id) {
                        c.enabled = !c.enabled;
                    }
                    changed = true;
                    ui.close();
                }
                if ui.button("Удалить").clicked() {
                    delete = Some(id);
                    ui.close();
                }
            });
        }
        if let Some(id) = sel {
            self.selected_c = Some(id);
            self.selected = None;
        }
        if let Some(id) = delete {
            self.scene.constraints.retain(|c| c.id != id);
            if self.selected_c == Some(id) {
                self.selected_c = None;
            }
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
    }

    // -----------------------------------------------------------------------
    // Плавающий диалог операции (как диалог фичи в Onshape)

    fn dialog(&mut self, ctx: &egui::Context, anchor: egui::Pos2, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        let (title, icon) = if tool != Tool::Select {
            (tool.title().to_string(), Some(tool.icon()))
        } else if let Some(c) = self.selected_c.and_then(|id| self.scene.constraints.iter().find(|c| c.id == id)) {
            ("Ограничение".to_string(), Some(constraint_icon(&c.kind)))
        } else if let Some(o) = self.selected.and_then(|id| self.scene.get(id)) {
            (o.name.clone(), Some(kind_icon(&o.def)))
        } else {
            return;
        };
        egui::Window::new("dialog")
            .title_bar(false)
            .fixed_pos(anchor)
            .resizable(false)
            .collapsible(false)
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .inner_margin(egui::Margin::same(8))
                    .corner_radius(6.0),
            )
            .show(ctx, |ui| {
                ui.set_width(270.0);
                let mut ok = false;
                let mut cancel = false;
                ui.horizontal(|ui| {
                    if let Some(i) = icon {
                        icons::small(ui, i);
                    }
                    ui.label(RichText::new(&title).strong().size(15.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("✖").color(red())).frame(false))
                            .on_hover_text("Отмена (Esc)")
                            .clicked()
                        {
                            cancel = true;
                        }
                        let can_ok = tool != Tool::Select && !(tool.is_constraint() && tool != Tool::Dimension);
                        if can_ok
                            && ui
                                .add(egui::Button::new(RichText::new("✔").color(OK_COLOR)).frame(false))
                                .on_hover_text("Применить")
                                .clicked()
                        {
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
                if ok {
                    if tool.is_constraint() {
                        self.advance_constraint(true);
                    } else {
                        self.create_object();
                    }
                }
                if cancel {
                    if tool == Tool::Select {
                        self.selected = None;
                        self.selected_c = None;
                    } else if self.form.busy() {
                        self.form.reset_input();
                    } else {
                        self.set_tool(Tool::Select);
                    }
                }
            });
    }

    fn selection_box(&mut self, ui: &mut egui::Ui, label: &str, idx: usize) {
        ui.label(label);
        let txt = self
            .form
            .slots
            .get(idx)
            .and_then(|id| self.scene.get(*id))
            .map(|o| o.name.clone());
        let filled = txt.is_some();
        let active = idx == self.form.slots.len();
        let fill = if filled {
            Color32::from_rgb(220, 235, 252)
        } else if active {
            Color32::from_rgb(255, 248, 220)
        } else {
            Color32::from_gray(245)
        };
        let resp = egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, Color32::from_gray(200)))
            .corner_radius(3.0)
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.set_min_width(150.0);
                ui.label(txt.unwrap_or_else(|| if active { "▸ выберите…".into() } else { "—".into() }));
            })
            .response;
        if filled && resp.interact(egui::Sense::click()).on_hover_text("Щёлкните, чтобы очистить").clicked() {
            self.form.slots.truncate(idx);
        }
        ui.end_row();
    }

    fn tool_params(&mut self, ui: &mut egui::Ui) {
        let tool = self.form.tool;
        if tool == Tool::Plane {
            let before = self.form.plane_mode;
            egui::ComboBox::from_id_salt("dlg_plane_mode")
                .width(250.0)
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
        egui::Grid::new("dlg_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            if !tool.is_constraint() {
                ui.label("Имя");
                ui.add(egui::TextEdit::singleline(&mut self.form.name).desired_width(150.0));
                ui.end_row();
            }
            if tool == Tool::Point {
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
                    ui.radio_value(axis, Axis::Z, "горизонтальная ∥ П₁");
                    ui.radio_value(axis, Axis::Y, "фронтальная ∥ П₂");
                    ui.radio_value(axis, Axis::X, "профильная ∥ П₃");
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
            for (i, (label, _)) in spec.iter().enumerate() {
                self.selection_box(ui, label, i);
            }
            if tool.is_constraint() {
                ui.label("Поле");
                ui.horizontal(|ui| {
                    for p in [Proj::H, Proj::V, Proj::W] {
                        let on = self.form.cproj == Some(p);
                        if ui.selectable_label(on, p.name()).clicked() {
                            self.form.cproj = Some(p);
                        }
                    }
                });
                ui.end_row();
                let n = self.form.slots.len();
                for i in 0..=n.min(1) {
                    let label = if i == 0 { "Объект 1" } else { "Объект 2" };
                    self.selection_box(ui, label, i);
                }
            }
        });
        if tool.is_constraint() {
            ui.label(
                RichText::new("Поле определяется проекцией, по которой вы щёлкнули на эпюре.")
                    .small()
                    .weak(),
            );
        }
        if tool == Tool::Point {
            ui.label(RichText::new("✔ — создать по координатам, или щёлкните на эпюре.").small().weak());
        }
        // значение последнего созданного размера — сразу можно поправить
        if let Some(cid) = self.form.last_dim {
            let mut changed = false;
            if let Some(c) = self.scene.constraints.iter_mut().find(|c| c.id == cid) {
                let angle = c.kind.is_angle();
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Значение размера:").strong());
                    if let Some(v) = c.kind.value_mut() {
                        let mut dv = egui::DragValue::new(v).speed(0.25).range(0.0..=f64::INFINITY);
                        if angle {
                            dv = dv.suffix("°").range(0.0..=180.0);
                        }
                        changed = ui.add(dv).changed();
                    }
                });
            }
            if changed {
                self.dirty = true;
            }
        }
    }

    fn properties(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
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
            if let Some(v) = c.kind.value_mut() {
                ui.horizontal(|ui| {
                    ui.label("Значение");
                    let mut dv = egui::DragValue::new(v).speed(0.25).range(0.0..=f64::INFINITY);
                    if angle {
                        dv = dv.suffix("°").range(0.0..=180.0);
                    }
                    changed |= ui.add(dv).changed();
                });
            }
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut c.enabled, "Включено").changed();
                if ui.button("Удалить").clicked() {
                    delete = true;
                }
            });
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

        let Some(id) = self.selected else { return };
        let Some(obj) = self.scene.get(id) else { return };
        let desc = self.scene.describe(&obj.def);
        let deps = self.scene.dependents(id).len() - 1;
        let o = self.scene.get_mut(id).unwrap();
        let mut changed = false;
        egui::Grid::new("props").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Имя");
            ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(150.0));
            ui.end_row();
            ui.label("Цвет");
            ui.color_edit_button_srgb(&mut o.color);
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
                    ui.label("Натур. величина");
                    ui.label(fmt(d.len()));
                    ui.end_row();
                    ui.label("Проекции");
                    ui.label(format!(
                        "|П₁| = {}, |П₂| = {}",
                        fmt(d.x.hypot(d.y)),
                        fmt(d.x.hypot(d.z))
                    ));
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

    fn rename_window(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = &mut self.renaming else { return };
        let mut done = false;
        let mut cancel = false;
        egui::Window::new("Переименовать")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let r = ui.text_edit_singleline(name);
                r.request_focus();
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = true;
                }
                ui.horizontal(|ui| {
                    done |= ui.button("OK").clicked();
                    cancel = ui.button("Отмена").clicked();
                });
            });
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

    fn overlay(&self, geo: &HashMap<Id, Geo>, bx: &crate::geom::Aabb) -> Overlay {
        let mut ov = Overlay {
            pending: self.form.pending,
            notes: Vec::new(),
            placing: self.form.tool == Tool::Point || self.form.tool == Tool::Dimension,
        };
        if self.settings.show_constraints {
            for c in self.scene.constraints.iter().filter(|c| c.enabled) {
                if let Some(at) = constraints::anchor(&c.kind, geo, bx) {
                    ov.notes.push(Note {
                        at,
                        proj: c.proj,
                        text: constraints::glyph(&c.kind),
                        ok: constraints::error(c, geo).is_some_and(|e| e <= constraints::SATISFIED),
                        selected: self.selected_c == Some(c.id),
                    });
                }
            }
        }
        ov
    }

    /// Объекты, подсвечиваемые в видах.
    fn highlighted(&self) -> Vec<Id> {
        let mut v: Vec<Id> = self.selected.into_iter().collect();
        v.extend(self.form.slots.iter().copied());
        if let Some(c) = self.selected_c.and_then(|id| self.scene.constraints.iter().find(|c| c.id == id)) {
            v.extend(c.kind.refs());
        }
        v
    }
}

fn o_name(scene: &Scene, id: Id) -> String {
    scene.get(id).map(|o| o.name.clone()).unwrap_or_default()
}

/// Точка прямой, проекция которой ближе всего к указанной точке поля эпюра.
fn point_on_line_from_projection(l: crate::geom::Line3, pr: Proj, uv: (f64, f64)) -> Option<V3> {
    let (pu, pv) = pr.uv(l.p);
    let (du, dv) = pr.uv(l.d);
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
            if self.form.busy() {
                self.form.reset_input();
            } else if self.form.tool != Tool::Select {
                self.set_tool(Tool::Select);
            } else {
                self.selected = None;
                self.selected_c = None;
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

        egui::Panel::top("menu")
            .frame(egui::Frame::new().fill(Color32::from_gray(238)).inner_margin(egui::Margin::symmetric(8, 4)))
            .show(ui, |ui| self.menu_bar(ui, &geo));
        egui::Panel::top("toolbar")
            .frame(egui::Frame::new().fill(Color32::from_gray(250)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(Color32::from_gray(238)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::small(ui, self.form.tool.icon());
                    ui.label(RichText::new(self.form.tool.title()).strong());
                    ui.label(RichText::new(self.form.hint()).color(Color32::from_rgb(40, 90, 160)));
                });
            });
        egui::Panel::left("tree")
            .resizable(true)
            .default_size(250.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.feature_tree(ui, &geo));
            });

        let geo = self.scene.evaluate();
        let bx = work_box(&geo);
        let overlay = self.overlay(&geo, &bx);
        let hl = self.highlighted();
        let mut dialog_anchor = egui::Pos2::ZERO;

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            dialog_anchor = rect.min + egui::vec2(10.0, 30.0);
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
            let out2 = self
                .view2d
                .show(ui, r2d, &mut self.scene, &geo, &bx, &self.settings, &hl, &overlay);
            let p3 = self.view3d.show(ui, r3d, &self.scene, &geo, &bx, &self.settings, &hl);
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
                self.handle_pick(p, None);
            }
        });

        let geo = self.scene.evaluate();
        self.dialog(&ctx, dialog_anchor, &geo);
        if self.dirty {
            ctx.request_repaint();
        }
        self.rename_window(&ctx);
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
