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
use crate::measure::{self, MKind, MStep, Measure};
use crate::scene::*;
use crate::view2d::{Click2D, View2D};
use crate::view3d::View3D;
use egui::{Color32, RichText};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// Инструменты

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    Select,
    Point,
    Segment,
    Line,
    Plane3,
    Plane,
    Circle,
    Arc,
    Spline,
    Bezier,
    CurveEq,
    Ruled,
    NonRuled,
    Loft,
    Sweep,
    Prism,
    Pyramid,
    Unfold,
    PointLL,
    PointLP,
    LinePP,
    SurfPlane,
    LineSurf,
    SurfSurf,
    PointSurf,
    Dimension,
    Coincident,
    Parallel,
    Perp,
    Horizontal,
    Vertical,
    Equal,
    Fix,
    AuxPlane,
    Rotate,
    Align,
    TrueLen,
    EpLine,
    MeasDist,
    MeasAngle,
    MeasPointPlane,
    MeasLinePlane,
    MeasPlanes,
}

impl Tool {
    /// Группы панели инструментов (разделяются чертой, как в Onshape).
    const GROUPS: [&'static [Tool]; 10] = [
        &[Tool::Select],
        &[Tool::Point, Tool::Segment, Tool::Line, Tool::Plane3, Tool::Plane],
        &[Tool::Circle, Tool::Arc, Tool::Spline, Tool::Bezier, Tool::CurveEq],
        &[Tool::Ruled, Tool::NonRuled, Tool::Loft, Tool::Sweep, Tool::Prism, Tool::Pyramid],
        &[Tool::PointLL, Tool::PointLP, Tool::LinePP],
        &[Tool::PointSurf, Tool::LineSurf, Tool::SurfPlane, Tool::SurfSurf],
        &[Tool::AuxPlane, Tool::Rotate, Tool::Align],
        &[Tool::TrueLen, Tool::EpLine, Tool::Unfold],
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
        &[
            Tool::MeasDist,
            Tool::MeasAngle,
            Tool::MeasPointPlane,
            Tool::MeasLinePlane,
            Tool::MeasPlanes,
        ],
    ];

    fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Point => Icon::Point,
            Tool::Segment => Icon::Segment,
            Tool::Line => Icon::Line,
            Tool::Plane => Icon::Plane,
            Tool::Plane3 => Icon::Plane3,
            Tool::Circle => Icon::Circle,
            Tool::Spline => Icon::Spline,
            Tool::Arc => Icon::Arc,
            Tool::Loft => Icon::Loft,
            Tool::Sweep => Icon::Sweep,
            Tool::Prism => Icon::Prism,
            Tool::Pyramid => Icon::Pyramid,
            Tool::Unfold => Icon::Unfold,
            Tool::Bezier => Icon::Bezier,
            Tool::CurveEq => Icon::CurveEq,
            Tool::Ruled => Icon::Ruled,
            Tool::NonRuled => Icon::NonRuled,
            Tool::PointLL => Icon::LineLine,
            Tool::PointLP => Icon::LinePlane,
            Tool::LinePP => Icon::PlanePlane,
            Tool::SurfPlane => Icon::SurfPlane,
            Tool::LineSurf => Icon::LineSurf,
            Tool::SurfSurf => Icon::SurfSurf,
            Tool::PointSurf => Icon::PointSurf,
            Tool::Dimension => Icon::Dimension,
            Tool::Coincident => Icon::Coincident,
            Tool::Parallel => Icon::Parallel,
            Tool::Perp => Icon::Perp,
            Tool::Horizontal => Icon::Horizontal,
            Tool::Vertical => Icon::Vertical,
            Tool::Equal => Icon::Equal,
            Tool::Fix => Icon::Fix,
            Tool::AuxPlane => Icon::AuxPlane,
            Tool::Rotate => Icon::Rotate,
            Tool::Align => Icon::Align,
            Tool::TrueLen => Icon::TrueLen,
            Tool::EpLine => Icon::EpLine,
            Tool::MeasDist => Icon::MeasDist,
            Tool::MeasAngle => Icon::MeasAngle,
            Tool::MeasPointPlane => Icon::MeasPointPlane,
            Tool::MeasLinePlane => Icon::MeasLinePlane,
            Tool::MeasPlanes => Icon::MeasPlanes,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Tool::Select => "Выбор",
            Tool::Point => "Точка",
            Tool::Segment => "Отрезок",
            Tool::Line => "Прямая",
            Tool::Plane => "Плоскость",
            Tool::Plane3 => "Плоскость по 3 точкам",
            Tool::Circle => "Окружность",
            Tool::Spline => "Кривая по точкам",
            Tool::Arc => "Дуга",
            Tool::Loft => "Поверхность по сечениям",
            Tool::Sweep => "Поверхность по направляющим",
            Tool::Prism => "Призма",
            Tool::Pyramid => "Пирамида",
            Tool::Unfold => "Развёртка",
            Tool::Bezier => "Кривая Безье",
            Tool::CurveEq => "Кривая по уравнениям",
            Tool::Ruled => "Линейчатая поверхность",
            Tool::NonRuled => "Поверхность вращения / нелинейчатая",
            Tool::PointLL => "Пересечение прямых",
            Tool::PointLP => "Пересечение прямой и плоскости",
            Tool::LinePP => "Пересечение плоскостей",
            Tool::SurfPlane => "Сечение поверхности плоскостью",
            Tool::LineSurf => "Пересечение прямой с поверхностью",
            Tool::SurfSurf => "Пересечение поверхностей",
            Tool::PointSurf => "Точка на поверхности",
            Tool::Dimension => "Размер",
            Tool::Coincident => "Совпадение / принадлежность",
            Tool::Parallel => "Параллельность",
            Tool::Perp => "Перпендикулярность",
            Tool::Horizontal => "Горизонтальность",
            Tool::Vertical => "Вертикальность",
            Tool::Equal => "Равенство",
            Tool::Fix => "Фиксация",
            Tool::AuxPlane => "Дополнительная плоскость проекций",
            Tool::Rotate => "Вращение",
            Tool::Align => "Совмещение",
            Tool::TrueLen => "Прямоугольный треугольник",
            Tool::EpLine => "Линия построения",
            t => match t.measure() {
                Some(k) => k.title(),
                None => "",
            },
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Tool::Select => "Выбор и перемещение (Esc). Проекции точек на эпюре можно перетаскивать.",
            Tool::Point => "Точка: по координатам или двумя щелчками на эпюре (π₂, затем π₁ на линии связи). \
                            Щелчок по проекции прямой — точка на прямой.",
            Tool::Segment => "Отрезок по двум точкам",
            Tool::Line => "Прямая через две точки",
            Tool::Plane => "Плоскость: через прямую, уровня, проецирующая, ⊥ прямой, ∥ плоскости…",
            Tool::Plane3 => "Плоскость по трём точкам: щёлкните три точки",
            Tool::Circle => "Окружность: уровня (центр, радиус), через три точки или по центру, точке \
                             на окружности и точке её плоскости",
            Tool::Arc => "Дуга окружности: через три точки или по центру, начальной точке и \
                          направлению на конец",
            Tool::Loft => "Поверхность по сечениям: щёлкайте линии-сечения по порядку (отрезки, кривые, \
                           окружности); ✔ или Enter — готово",
            Tool::Sweep => "Кинематическая поверхность: сечение (образующая) движется вдоль одной или \
                            нескольких направляющих; ✔ или Enter — готово",
            Tool::Prism => "Призма: щёлкайте вершины основания по порядку, щелчок по первой — замкнуть \
                            основание; затем вершину верхнего основания над первой точкой (боковое ребро)",
            Tool::Pyramid => "Пирамида: щёлкайте вершины основания по порядку, щелчок по первой — замкнуть \
                              основание; затем вершину пирамиды",
            Tool::Unfold => "Развёртка призмы, пирамиды, цилиндра или конуса: щёлкните тело. Линии сечений и \
                             точки на теле переносятся на развёртку",
            Tool::Spline => "Кривая через точки: щёлкайте точки по порядку; ✔ или Enter — готово, \
                             щелчок по первой точке — замкнуть",
            Tool::Bezier => "Кривая Безье по опорным точкам: щёлкайте точки по порядку (первая и последняя лежат \
                             на кривой, остальные её «притягивают»); ✔ или Enter — готово",
            Tool::CurveEq => "Параметрическая кривая x(t), y(t), z(t): винтовая линия, спираль, эллипс… \
                              Можно отсчитывать координаты от точки",
            Tool::Ruled => "Линейчатая поверхность: цилиндрическая, коническая, с двумя направляющими \
                            (цилиндроид, косая плоскость); ограничивается направляющими или плоскостью",
            Tool::NonRuled => "Поверхность вращения (ось + образующая), сфера, тор",
            Tool::PointLL => "Точка пересечения двух прямых",
            Tool::PointLP => "Точка пересечения прямой и плоскости",
            Tool::LinePP => "Линия пересечения двух плоскостей",
            Tool::SurfPlane => "Сечение поверхности плоскостью: щёлкните поверхность, затем секущую плоскость. \
                                Натуральную величину сечения можно построить в свойствах (совмещением)",
            Tool::LineSurf => "Точки входа и выхода прямой: щёлкните прямую (отрезок), затем поверхность. \
                               Для выбранной точки показано решение через вспомогательную проецирующую плоскость",
            Tool::SurfSurf => "Линия пересечения двух поверхностей: щёлкните обе. Для выбранной линии \
                               показан способ вспомогательных секущих плоскостей уровня",
            Tool::PointSurf => "Точка на поверхности по одной проекции: щёлкните поверхность, затем место \
                                в любом поле — недостающая проекция строится по параллели (сечению уровня). \
                                Точки ставятся цепочкой, Esc — завершить",
            Tool::Dimension => "Размер в проекции: отрезок → длина проекции; две точки или точка и прямая → \
                                расстояние; две прямые → угол",
            Tool::Coincident => "Совпадение проекций двух точек или принадлежность проекции точки проекции прямой",
            Tool::Parallel => "Параллельность проекций двух прямых или прямой и прямой через две точки; ось доп. плоскости ∥ прямой",
            Tool::Perp => "Перпендикулярность проекций двух прямых или прямой и прямой через две точки; ось доп. плоскости ⊥ прямой",
            Tool::Horizontal => "Проекция прямой (или двух точек) параллельна оси эпюра",
            Tool::Vertical => "Проекция прямой (или двух точек) по линии связи — перпендикулярна оси",
            Tool::Equal => "Равенство длин проекций двух отрезков",
            Tool::Fix => "Закрепить точку: решатель её не двигает",
            Tool::AuxPlane => "Способ замены плоскостей проекций: новая плоскость π₄ (π₅…) ⊥ π₁ или π₂. \
                               Щёлкните две точки новой оси в поле π₁ или π₂ — на эпюре появятся \
                               новые проекции точек (Aᴵⱽ…), в 3D — сама плоскость",
            Tool::TrueLen => "Метод прямоугольного треугольника: щёлкните проекцию отрезка — на ней строится \
                              треугольник; гипотенуза — натуральная величина, угол — наклон к плоскости проекций",
            Tool::EpLine => "Линия построения — только на эпюре, в 3D не строится: два щелчка (по проекциям \
                             точек — линия следует за ними); цепочкой, Esc — завершить",
            Tool::Align => "Способ совмещения: плоскость поворачивается вокруг своего следа (или линии уровня) \
                            до совмещения с плоскостью проекций — фигура в ней видна в натуральную величину; \
                            есть и обратный поворот",
            Tool::Rotate => "Способ вращения: поворот точки, отрезка, прямой или плоскости вокруг \
                             проецирующей оси, проходящей через точку (ось ⊥ выбранной плоскости). \
                             Щёлкните центр, затем объект; угол — в диалоге или «∥ оси»",
            Tool::MeasDist => "Натуральная длина отрезка, расстояние между двумя точками или от точки до прямой. \
                               Только для анализа: на эпюре не сохраняется",
            Tool::MeasAngle => "Натуральный угол между двумя прямыми (в т.ч. скрещивающимися)",
            Tool::MeasPointPlane => "Расстояние от точки до плоскости",
            Tool::MeasLinePlane => "Угол прямой с плоскостью",
            Tool::MeasPlanes => "Угол между плоскостями (линейный угол двугранного угла)",
        }
    }

    fn is_constraint(self) -> bool {
        matches!(
            self,
            Tool::Dimension
                | Tool::Coincident
                | Tool::Parallel
                | Tool::Horizontal
                | Tool::Vertical
                | Tool::Perp
                | Tool::Equal
                | Tool::Fix
        )
    }

    /// Инструмент анализа 3D.
    fn measure(self) -> Option<MKind> {
        match self {
            Tool::MeasDist => Some(MKind::Dist),
            Tool::MeasAngle => Some(MKind::Angle),
            Tool::MeasPointPlane => Some(MKind::PointPlane),
            Tool::MeasLinePlane => Some(MKind::LinePlane),
            Tool::MeasPlanes => Some(MKind::Planes),
            _ => None,
        }
    }

    /// Инструмент работает без диалога (ограничения, анализ).
    fn dialogless(self) -> bool {
        self.is_constraint() || self.measure().is_some() || matches!(self, Tool::Segment | Tool::Line)
    }

    fn result_kind(self) -> Kind {
        match self {
            Tool::Segment | Tool::Line | Tool::LinePP => Kind::Linear,
            Tool::Plane | Tool::Plane3 => Kind::Plane,
            Tool::Circle | Tool::Arc | Tool::Spline | Tool::Bezier | Tool::CurveEq => Kind::Curve,
            Tool::Ruled | Tool::NonRuled | Tool::Loft | Tool::Sweep => Kind::Surface,
            Tool::AuxPlane => Kind::Aux,
            Tool::TrueLen | Tool::EpLine => Kind::Epure,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum CircleMode {
    #[default]
    Level,
    ThreePoints,
    CenterPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum ArcMode {
    #[default]
    ThreePoints,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum RuledMode {
    #[default]
    Cylinder,
    CylinderToPlane,
    Cone,
    TwoDirectrices,
}

impl RuledMode {
    const ALL: [RuledMode; 4] = [
        RuledMode::Cylinder,
        RuledMode::CylinderToPlane,
        RuledMode::Cone,
        RuledMode::TwoDirectrices,
    ];
    fn title(self) -> &'static str {
        match self {
            RuledMode::Cylinder => "цилиндрическая (направляющая + образующая)",
            RuledMode::CylinderToPlane => "цилиндрическая до плоскости",
            RuledMode::Cone => "коническая (направляющая + вершина)",
            RuledMode::TwoDirectrices => "с двумя направляющими (цилиндроид, косая пл.)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum SurfMode {
    #[default]
    Revolution,
    Sphere,
    SphereCP,
    Ellipsoid,
    Torus,
}

impl SurfMode {
    const ALL: [SurfMode; 5] =
        [SurfMode::Revolution, SurfMode::Sphere, SurfMode::SphereCP, SurfMode::Ellipsoid, SurfMode::Torus];
    fn title(self) -> &'static str {
        match self {
            SurfMode::Revolution => "вращения (ось + образующая)",
            SurfMode::Sphere => "сфера / шар (центр, R)",
            SurfMode::SphereCP => "сфера (центр + точка на ней)",
            SurfMode::Ellipsoid => "эллипсоид (центр, полуоси)",
            SurfMode::Torus => "тор",
        }
    }
}

const P: &[Kind] = &[Kind::Point];
const DIRX: &[Kind] = &[Kind::Linear, Kind::Curve];
const LN: &[Kind] = &[Kind::Linear];
const PL: &[Kind] = &[Kind::Plane, Kind::Aux];
const ROT: &[Kind] = &[Kind::Point, Kind::Linear, Kind::Plane, Kind::Curve];
const PLN: &[Kind] = &[Kind::Plane];
const SRF: &[Kind] = &[Kind::Surface];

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
    circle_mode: CircleMode,
    ruled_mode: RuledMode,
    surf_mode: SurfMode,
    radius: f64,
    small: f64,
    name: String,
    xyz: [f64; 3],
    /// Выбранные объекты (для построений — по слотам, для ограничений — по порядку).
    slots: Vec<Id>,
    /// Поля ввода открытого диалога по порядку (id, числовое ли) — для клавиатуры.
    fields: Vec<(egui::Id, bool)>,
    /// Какой диалог открыт: при смене — фокус на первое поле.
    dlg_key: Option<(Tool, Option<Id>, Option<Id>)>,
    /// Поставить фокус на первое поле в следующем кадре.
    refocus: bool,
    /// Поле эпюра, в котором выбран каждый объект из `slots` (для ограничений).
    slot_projs: Vec<Option<Proj>>,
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
    /// Замкнуть строящуюся кривую.
    spline_closed: bool,
    /// Первая точка новой оси дополнительной плоскости проекций (на эпюре)
    /// и поле, в котором она указана (для основной базовой плоскости).
    aux_first: Option<(f64, f64)>,
    aux_field: Option<Proj>,
    /// Текущая дополнительная плоскость (None — текущая основная `cur_main`).
    aux_base: Option<Id>,
    /// Текущая основная плоскость, когда доп. не выбрана.
    cur_main: Proj,
    /// Ось перехода, по которой строится точка двумя щелчками.
    pt_axis: Option<(PlaneRef, PlaneRef)>,
    /// Первая проекция точки в паре с доп. плоскостью: (в поле второй плоскости?, точка эпюра).
    pending_aux: Option<(bool, (f64, f64))>,
    /// Вращение: угол (°) и плоскость, ⊥ которой ось (None — текущая).
    rot_angle: f64,
    rot_plane: Option<PlaneRef>,
    /// Кривая по уравнениям: x(t), y(t), z(t), границы t (формулы-константы, например 2pi)
    /// и отсчёт от точки.
    eq: [String; 3],
    eq_t: [String; 2],
    eq_origin: bool,
    arc_mode: ArcMode,
    /// Дуга по центру: большая дуга.
    arc_big: bool,
    /// Полуоси эллипсоида вдоль x, y, z.
    semi: [f64; 3],
    /// Совмещение: с какой плоскостью проекций, вокруг линии уровня (иначе — следа),
    /// в другую сторону, доля поворота, обратный поворот.
    align_onto: Proj,
    align_level: bool,
    align_flip: bool,
    align_frac: f64,
    align_back: bool,
    /// Линия построения: первая точка, штриховая, продолжить в обе стороны.
    ep_first: Option<EpPt>,
    ep_dashed: bool,
    ep_ext: bool,
    /// Точка на поверхности: дальняя от наблюдателя (невидимая).
    surf_back: bool,
    /// Призма / пирамида: основание замкнуто, ждём вершину.
    poly_closed: bool,
}

/// Определение объекта, построенного только по точкам, с заменой точек (`None` — объект
/// не такой).
fn remap_def(def: &Def, m: &dyn Fn(Id) -> Id) -> Option<Def> {
    Some(match *def {
        Def::Segment { a, b } => Def::Segment { a: m(a), b: m(b) },
        Def::Line { a, b } => Def::Line { a: m(a), b: m(b) },
        Def::Plane3P { a, b, c } => Def::Plane3P { a: m(a), b: m(b), c: m(c) },
        Def::Circle3P { a, b, c } => Def::Circle3P { a: m(a), b: m(b), c: m(c) },
        Def::CircleCPP { c, a, b } => Def::CircleCPP { c: m(c), a: m(a), b: m(b) },
        Def::Arc3P { a, b, c } => Def::Arc3P { a: m(a), b: m(b), c: m(c) },
        Def::ArcC { c, a, b, big } => Def::ArcC { c: m(c), a: m(a), b: m(b), big },
        Def::Spline { ref pts, closed } => Def::Spline { pts: pts.iter().map(|p| m(*p)).collect(), closed },
        Def::Bezier { ref pts } => Def::Bezier { pts: pts.iter().map(|p| m(*p)).collect() },
        _ => return None,
    })
}

/// Готовые кривые для инструмента «Кривая по уравнениям»: название, x, y, z, t0, t1.
const EQ_PRESETS: [(&str, [&str; 5]); 8] = [
    ("Винтовая линия", ["50 + 25cos(t)", "40 + 25sin(t)", "10 + 4t", "0", "4pi"]),
    ("Коническая спираль", ["50 + 2t cos(t)", "40 + 2t sin(t)", "5 + 3t", "0", "4pi"]),
    ("Окружность уровня", ["50 + 30cos(t)", "40 + 30sin(t)", "30", "0", "2pi"]),
    ("Эллипс (фронтальный)", ["50 + 35cos(t)", "30", "40 + 20sin(t)", "0", "2pi"]),
    ("Парабола (фронтальная)", ["t", "30", "10 + 0.02(t - 50)^2", "0", "100"]),
    ("Синусоида (горизонтальная)", ["t", "40 + 15sin(t/8)", "20", "0", "100"]),
    ("Кривая Вивиани", ["50 + 20(1 + cos(t))", "40 + 20sin(t)", "10 + 40sin(t/2)", "0", "4pi"]),
    ("Сферическая локсодрома", ["50 + 35cos(t)/cosh(t/4)", "40 + 35sin(t)/cosh(t/4)", "45 + 35tanh(t/4)", "-6pi", "6pi"]),
];

/// Значение константной формулы (граница параметра t).
fn eval_const(s: &str) -> Result<f64, String> {
    let e = crate::expr::parse(s)?;
    let v = e.eval(0.0);
    if e.uses_t() || !v.is_finite() {
        return Err("граница t должна быть числом (можно pi, 2pi…)".into());
    }
    Ok(v)
}

/// Плоскость проекций: основная или дополнительная.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaneRef {
    Main(Proj),
    Aux(Id),
}

impl Default for PlaneRef {
    fn default() -> Self {
        PlaneRef::Main(Proj::H)
    }
}

impl Form {
    fn set_eq_preset(&mut self, i: usize) {
        let f = EQ_PRESETS[i].1;
        self.eq = [f[0], f[1], f[2]].map(String::from);
        self.eq_t = [f[3], f[4]].map(String::from);
    }

    fn slot_spec(&self) -> Vec<Slot> {
        match self.tool {
            Tool::PointLL => vec![("Прямая 1", LN), ("Прямая 2", LN)],
            Tool::PointLP => vec![("Прямая", LN), ("Плоскость", PL)],
            Tool::Segment | Tool::Line => vec![("Точка 1", P), ("Точка 2", P)],
            Tool::LinePP => vec![("Плоскость 1", PL), ("Плоскость 2", PL)],
            Tool::SurfPlane => vec![("Поверхность", SRF), ("Секущая плоскость", PL)],
            Tool::LineSurf => vec![("Прямая", LN), ("Поверхность", SRF)],
            Tool::SurfSurf => vec![("Поверхность 1", SRF), ("Поверхность 2", SRF)],
            Tool::PointSurf => vec![("Поверхность", SRF)],
            Tool::Rotate => vec![("Центр (ось через точку)", P), ("Объект", ROT)],
            Tool::Align if self.align_level => {
                vec![("Плоскость", PLN), ("Точка линии уровня", P), ("Объект", ROT)]
            }
            Tool::Align => vec![("Плоскость", PLN), ("Объект", ROT)],
            Tool::CurveEq if self.eq_origin => vec![("Начало отсчёта", P)],
            Tool::Plane3 => vec![("Точка 1", P), ("Точка 2", P), ("Точка 3", P)],
            Tool::Circle => match self.circle_mode {
                CircleMode::Level => vec![("Центр", P)],
                CircleMode::ThreePoints => vec![("Точка 1", P), ("Точка 2", P), ("Точка 3", P)],
                CircleMode::CenterPoint => {
                    vec![("Центр", P), ("Точка на окружности", P), ("Точка плоскости", P)]
                }
            },
            Tool::Arc => match self.arc_mode {
                ArcMode::ThreePoints => vec![("Начало", P), ("Промежуточная", P), ("Конец", P)],
                ArcMode::Center => vec![("Центр", P), ("Начало", P), ("Конец (направление)", P)],
            },
            Tool::Sweep => vec![("Сечение (образующая)", DIRX), ("Направляющая 1", DIRX)],
            Tool::Ruled => match self.ruled_mode {
                RuledMode::Cylinder => vec![("Направляющая", DIRX), ("Образующая (отрезок)", LN)],
                RuledMode::CylinderToPlane => vec![
                    ("Направляющая", DIRX),
                    ("Направление образующих", LN),
                    ("Ограничивающая плоскость", PL),
                ],
                RuledMode::Cone => vec![("Направляющая", DIRX), ("Вершина", P)],
                RuledMode::TwoDirectrices => vec![("Направляющая 1", DIRX), ("Направляющая 2", DIRX)],
            },
            Tool::NonRuled => match self.surf_mode {
                SurfMode::Revolution => vec![("Ось вращения", LN), ("Образующая", DIRX)],
                SurfMode::Sphere | SurfMode::Torus | SurfMode::Ellipsoid => vec![("Центр", P)],
                SurfMode::SphereCP => vec![("Центр", P), ("Точка на сфере", P)],
            },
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
        self.slot_projs.clear();
        self.pending = None;
        self.cproj = None;
        self.aux_first = None;
        self.pending_aux = None;
        self.ep_first = None;
        self.poly_closed = false;
    }

    fn busy(&self) -> bool {
        !self.slots.is_empty()
            || self.pending.is_some()
            || self.aux_first.is_some()
            || self.pending_aux.is_some()
            || self.ep_first.is_some()
    }

    fn build_object(&self) -> Result<Def, String> {
        let spec = self.slot_spec();
        if matches!(self.tool, Tool::Spline | Tool::Bezier) && self.slots.len() < 2 {
            return Err("Укажите хотя бы две точки".into());
        }
        if self.tool == Tool::Loft && self.slots.len() < 2 {
            return Err("Укажите хотя бы два сечения".into());
        }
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
            Tool::SurfPlane => Def::SurfSection { surf: ids[0], plane: ids[1] },
            Tool::SurfSurf => Def::SurfInter { a: ids[0], b: ids[1] },
            Tool::Plane3 => Def::Plane3P { a: ids[0], b: ids[1], c: ids[2] },
            Tool::Circle => match self.circle_mode {
                CircleMode::Level => Def::Circle {
                    c: ids[0],
                    axis: self.axis.unwrap_or(Axis::Z),
                    r: self.radius,
                },
                CircleMode::ThreePoints => Def::Circle3P { a: ids[0], b: ids[1], c: ids[2] },
                CircleMode::CenterPoint => Def::CircleCPP { c: ids[0], a: ids[1], b: ids[2] },
            },
            Tool::Arc => match self.arc_mode {
                ArcMode::ThreePoints => Def::Arc3P { a: ids[0], b: ids[1], c: ids[2] },
                ArcMode::Center => Def::ArcC { c: ids[0], a: ids[1], b: ids[2], big: self.arc_big },
            },
            Tool::Loft => Def::SurfLoft { sects: ids.clone() },
            Tool::Sweep => Def::SurfSweep { sect: ids[0], guides: ids[1..].to_vec() },
            Tool::Spline => Def::Spline { pts: ids.clone(), closed: false },
            Tool::Bezier => Def::Bezier { pts: ids.clone() },
            Tool::CurveEq => {
                let t0 = eval_const(&self.eq_t[0]).map_err(|e| format!("t от: {e}"))?;
                let t1 = eval_const(&self.eq_t[1]).map_err(|e| format!("t до: {e}"))?;
                let [x, y, z] = self.eq.clone().map(|f| f.trim().to_string());
                eval_curve_eq([&x, &y, &z], t0, t1, 8)?;
                Def::CurveEq { x, y, z, t0, t1, origin: ids.first().copied() }
            }
            Tool::Ruled => match self.ruled_mode {
                RuledMode::Cylinder => Def::SurfCyl { dir: ids[0], genr: ids[1], bound: None },
                RuledMode::CylinderToPlane => {
                    Def::SurfCyl { dir: ids[0], genr: ids[1], bound: Some(ids[2]) }
                }
                RuledMode::Cone => Def::SurfCone { dir: ids[0], apex: ids[1] },
                RuledMode::TwoDirectrices => Def::SurfRuled { a: ids[0], b: ids[1] },
            },
            Tool::NonRuled => match self.surf_mode {
                SurfMode::Revolution => Def::SurfRev { axis: ids[0], genr: ids[1] },
                SurfMode::Sphere => Def::Sphere { c: ids[0], r: self.radius },
                SurfMode::SphereCP => Def::SphereCP { c: ids[0], p: ids[1] },
                SurfMode::Ellipsoid => {
                    let [rx, ry, rz] = self.semi;
                    Def::Ellipsoid { c: ids[0], rx, ry, rz }
                }
                SurfMode::Torus => Def::Torus {
                    c: ids[0],
                    axis: self.axis.unwrap_or(Axis::Z),
                    big: self.radius,
                    small: self.small,
                },
            },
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
        if k.iter().any(|x| x.1 != Point && x.1 != Linear) {
            return Step::Err("Ограничения на эпюре задаются для точек и прямых (отрезков)".into());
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
            Tool::Parallel | Tool::Perp => {
                let perp = self.tool == Tool::Perp;
                match kinds[..] {
                    [] | [_] | [Linear, Point] | [Point, Linear] | [Point, Point] => Step::Wait,
                    [Linear, Linear] => Step::Done(if perp {
                        CKind::Perp { a: id(0), b: id(1) }
                    } else {
                        CKind::Parallel { a: id(0), b: id(1) }
                    }),
                    [Linear, Point, Point] => Step::Done(CKind::DirPts { line: id(0), p: id(1), q: id(2), perp }),
                    [Point, Linear, Point] => Step::Done(CKind::DirPts { line: id(1), p: id(0), q: id(2), perp }),
                    [Point, Point, Linear] => Step::Done(CKind::DirPts { line: id(2), p: id(0), q: id(1), perp }),
                    _ => Step::Err("Укажите две прямые или прямую и две точки".into()),
                }
            }
            Tool::Equal => match kinds[..] {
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
            Tool::AuxPlane => match (self.aux_first, self.aux_base) {
                (None, None) => {
                    "Щёлкните первую точку новой оси в поле π₁ или π₂ (можно по проекции точки).".into()
                }
                (None, Some(_)) => "Щёлкните первую точку новой оси рядом с проекциями на текущей \
                                    плоскости (выбрана справа на панели)."
                    .into(),
                (Some(_), _) => "Щёлкните вторую точку новой оси (Esc — отмена).".into(),
            },
            t if t.measure().is_some() => match self.slots.len() {
                0 => format!("{}: щёлкните объект на эпюре, в 3D или в дереве.", t.title()),
                _ => format!("{}: укажите второй объект.", t.title()),
            },
            Tool::Segment | Tool::Line => {
                let what = if self.tool == Tool::Segment { "отрезка" } else { "прямой" };
                let n = if self.slots.is_empty() { "первую" } else { "вторую" };
                match self.pending {
                    Some((p, ..)) => format!(
                        "Проекция новой точки в поле {} задана — щёлкните вторую на линии связи (Esc — отмена).",
                        p.name()
                    ),
                    None => format!(
                        "Щёлкните {n} точку {what}: существующую проекцию точки или пустое место \
                         (новая точка — двумя щелчками в разных полях). Esc — завершить."
                    ),
                }
            }
            Tool::Spline => format!(
                "Щёлкайте точки кривой по порядку (выбрано {}). ✔ или Enter — готово, щелчок по первой точке — замкнуть.",
                self.slots.len()
            ),
            Tool::Bezier => format!(
                "Щёлкайте опорные точки кривой Безье по порядку (выбрано {}, степень {}). ✔ или Enter — готово, \
                 щелчок по первой точке — замкнуть.",
                self.slots.len(),
                self.slots.len().saturating_sub(1)
            ),
            Tool::Loft => format!(
                "Щёлкайте сечения по порядку — отрезки, кривые, окружности (выбрано {}). ✔ или Enter — готово.",
                self.slots.len()
            ),
            Tool::Sweep if self.slots.len() >= 2 => format!(
                "Щёлкните ещё направляющие (выбрано {}) или ✔ / Enter — построить.",
                self.slots.len() - 1
            ),
            Tool::CurveEq if self.eq_origin && self.slots.is_empty() => {
                "Щёлкните точку — начало отсчёта координат кривой.".into()
            }
            Tool::CurveEq => "Задайте x(t), y(t), z(t) и границы t в диалоге (или выберите готовую кривую), затем ✔ / Enter.".into(),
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
            Tool::TrueLen => "Щёлкните проекцию отрезка в поле π₁, π₂ или π₃ — на ней построится прямоугольный \
                              треугольник (натуральная величина и угол наклона к этой плоскости)."
                .into(),
            Tool::EpLine if self.ep_first.is_some() => {
                "Щёлкните второй конец линии (по проекции точки или по пустому месту). Esc — завершить.".into()
            }
            Tool::EpLine => "Щёлкните начало линии построения: проекцию точки (линия будет следовать за ней) \
                             или любое место эпюра. В 3D линия не строится."
                .into(),
            Tool::Align => {
                let spec = self.slot_spec();
                match spec.get(self.slots.len()) {
                    Some((n, _)) if self.slots.len() < spec.len() - 1 => {
                        format!("Совмещение: укажите {} на эпюре, в 3D или в дереве.", n.to_lowercase())
                    }
                    Some(_) => "Совмещение: щёлкните объекты плоскости (точки, отрезки, плоскость ABC, \
                                окружность…)."
                        .into(),
                    None => "Щёлкните ещё объекты плоскости (повторный щелчок — убрать) или ✔ / Enter.".into(),
                }
            }
            Tool::Rotate if self.slots.len() >= 2 => {
                "Щёлкните ещё объекты (повернутся вместе) или задайте угол (плюс — против часовой стрелки) / «∥ оси», затем ✔ / Enter.".into()
            }
            Tool::Parallel | Tool::Perp if !self.slots.is_empty() => format!(
                "{}: укажите вторую прямую или две точки{pr} (прямая через них) — объекты из одного поля.",
                self.tool.title()
            ),
            t if t.is_constraint() => {
                if self.slots.is_empty() {
                    format!("{}: щёлкните проекцию объекта на эпюре.", t.title())
                } else {
                    format!("{}: укажите второй объект{pr} (объекты из одного поля).", t.title())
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

/// Логотип Project Draft 64×64, RGBA (иконка окна и значок в строке меню).
pub const LOGO_RGBA: &[u8] = include_bytes!("../assets/logo-64.rgba");
pub const LOGO_SIZE: u32 = 64;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct DgApp {
    scene: Scene,
    settings: Settings,
    view2d: View2D,
    view3d: View3D,
    #[serde(skip)]
    form: Form,
    /// Текстура логотипа для строки меню.
    #[serde(skip)]
    logo: Option<egui::TextureHandle>,
    /// Выбранные объекты (как в Onshape — щелчки добавляют к выбору) и поле,
    /// в котором объект выбран на эпюре.
    #[serde(skip)]
    sel: Vec<(Id, Option<Proj>)>,
    /// Размер, значение которого редактируется прямо на чертеже.
    #[serde(skip)]
    editing: Option<(Id, String)>,
    #[serde(skip)]
    note_rects: Vec<(Id, egui::Rect)>,
    /// Ограничения, с которыми конфликтует последнее отклонённое изменение.
    #[serde(skip)]
    conflicts: Vec<Id>,
    /// Измерения (анализ 3D) — не сохраняются и не показываются на эпюре.
    #[serde(skip)]
    measures: Vec<Measure>,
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
    /// История операций (undo/redo).
    #[serde(skip)]
    history: Option<crate::history::History>,
    /// Меню замены плоскостей (клавиша P): выбранная ось и сторона (0 — базовая
    /// плоскость, 1 — вторая).
    #[serde(skip)]
    plane_menu: Option<(usize, usize)>,
    /// Окно параметров листа.
    #[serde(skip)]
    sheet_win: bool,
    /// Формат запрошенного экспорта: "dxf", "svg" или "pdf".
    #[serde(skip)]
    export_kind: &'static str,
    /// Пошаговый просмотр построения.
    #[serde(skip)]
    play: Option<Play>,
    /// Текущее задание.
    #[serde(skip)]
    task: Option<TaskState>,
    #[serde(skip)]
    tasks_win: bool,
}

/// Пошаговый просмотр: сколько шагов (видимых объектов в порядке построения) показано.
struct Play {
    step: usize,
    playing: bool,
    last: f64,
}

/// Решаемое задание: номер, исходные объекты, итог последней проверки.
struct TaskState {
    idx: usize,
    given: std::collections::HashSet<Id>,
    verdict: Option<Vec<crate::tasks::Verdict>>,
    hint: bool,
}

impl Default for DgApp {
    fn default() -> Self {
        Self {
            scene: Scene::demo(),
            settings: Settings::default(),
            view2d: View2D::default(),
            view3d: View3D::default(),
            form: Form::default(),
            logo: None,
            sel: Vec::new(),
            editing: None,
            note_rects: Vec::new(),
            conflicts: Vec::new(),
            measures: Vec::new(),
            selected_c: None,
            json: None,
            renaming: None,
            dirty: true,
            lock: None,
            history: None,
            sheet_win: false,
            export_kind: "dxf",
            play: None,
            task: None,
            tasks_win: false,
            plane_menu: None,
        }
    }
}

/// Зарегистрировать поле ввода диалога для перехода Enter / ↑ / ↓.
fn reg(fields: &mut Vec<(egui::Id, bool)>, numeric: bool, r: egui::Response) -> egui::Response {
    fields.push((r.id, numeric));
    r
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
        Def::Plane3P { .. } => Icon::Plane3,
        Def::Circle { .. } | Def::Circle3P { .. } | Def::CircleCPP { .. } => Icon::Circle,
        Def::Arc3P { .. } | Def::ArcC { .. } => Icon::Arc,
        Def::SurfLoft { .. } => Icon::Loft,
        Def::Prism { .. } => Icon::Prism,
        Def::Pyramid { .. } => Icon::Pyramid,
        Def::Unfold { .. } => Icon::Unfold,
        Def::SurfSweep { .. } => Icon::Sweep,
        Def::Spline { .. } => Icon::Spline,
        Def::Bezier { .. } => Icon::Bezier,
        Def::CurveEq { .. } => Icon::CurveEq,
        Def::SurfCyl { .. } | Def::SurfCone { .. } | Def::SurfRuled { .. } => Icon::Ruled,
        Def::SurfRev { .. }
        | Def::Sphere { .. }
        | Def::SphereCP { .. }
        | Def::Ellipsoid { .. }
        | Def::Torus { .. } => Icon::NonRuled,
        Def::AuxProj { .. } => Icon::AuxPlane,
        Def::PointRot { .. } => Icon::Rotate,
        Def::PointAlign { .. } => Icon::Align,
        Def::TrueLen { .. } => Icon::TrueLen,
        Def::EpLine { .. } => Icon::EpLine,
        Def::SurfSection { .. } | Def::SectionTrue { .. } => Icon::SurfPlane,
        Def::SurfInter { .. } => Icon::SurfSurf,
        Def::PointLS { .. } => Icon::LineSurf,
        Def::PointSurf { .. } => Icon::PointSurf,
        _ => Icon::Plane,
    }
}

fn constraint_icon(k: &CKind) -> Icon {
    match k {
        CKind::Fix { .. } => Icon::Fix,
        CKind::Coincident { .. } => Icon::Coincident,
        CKind::Parallel { .. } => Icon::Parallel,
        CKind::Perp { .. } | CKind::DirPts { perp: true, .. } => Icon::Perp,
        CKind::DirPts { .. } => Icon::Parallel,
        CKind::Horizontal { .. } => Icon::Horizontal,
        CKind::Vertical { .. } => Icon::Vertical,
        CKind::Equal { .. } => Icon::Equal,
        _ => Icon::Dimension,
    }
}

impl DgApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app: DgApp = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        install_fonts(&cc.egui_ctx);
        app.scene.migrate_plane_names();
        set_dark(app.settings.dark);
        cc.egui_ctx.set_visuals(if app.settings.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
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
            if self.form.radius <= 0.0 {
                self.form.radius = 25.0;
                self.form.small = 8.0;
            }
            if t == Tool::Align && self.form.align_frac <= 0.0 {
                self.form.align_frac = 1.0;
            }
            if self.form.semi[0] <= 0.0 {
                self.form.semi = [40.0, 25.0, 18.0];
            }
            if t == Tool::CurveEq && self.form.eq[0].is_empty() {
                self.form.set_eq_preset(0);
            }
        }
    }

    /// Выбрать один объект (вместо текущего выбора).
    fn select_one(&mut self, id: Id, proj: Option<Proj>) {
        self.sel = vec![(id, proj)];
        self.selected_c = None;
    }

    /// Единственный выбранный объект.
    fn single(&self) -> Option<Id> {
        match self.sel[..] {
            [(id, _)] => Some(id),
            _ => None,
        }
    }

    /// Щелчок по иконке инструмента. Для ограничений — как в скетчере Onshape:
    /// если подходящие объекты уже выбраны, ограничение накладывается сразу,
    /// иначе инструмент включается и ждёт выбора объектов.
    fn tool_clicked(&mut self, t: Tool) {
        if self.form.tool == t {
            self.set_tool(Tool::Select);
            return;
        }
        if t.measure().is_some() && !self.sel.is_empty() {
            let sel = std::mem::take(&mut self.sel);
            self.set_tool(t);
            self.form.slots = sel.iter().map(|s| s.0).collect();
            if self.advance_measure() {
                let msg = self.form.message.take();
                self.set_tool(Tool::Select);
                self.form.message = msg;
            }
            return;
        }
        if t.is_constraint() && !self.sel.is_empty() {
            let sel = std::mem::take(&mut self.sel);
            self.set_tool(t);
            if self.try_aux_align(t, &sel) {
                if self.form.slots.is_empty() {
                    let msg = self.form.message.take();
                    self.set_tool(Tool::Select);
                    self.form.message = msg;
                }
                return;
            }
            let projs: Vec<Option<Proj>> = sel.iter().map(|s| s.1).collect();
            let pr = projs[0];
            if projs.iter().any(|p| *p != pr) {
                self.set_tool(t);
                self.form.message = Some((
                    false,
                    "Ограничение не может связывать объекты разных полей эпюра — выберите объекты заново".into(),
                ));
                return;
            }
            let Some(pr) = pr else {
                self.set_tool(t);
                self.form.message =
                    Some((false, "Ограничения задаются на эпюре — щёлкните проекции объектов".into()));
                return;
            };
            self.set_tool(t);
            self.form.slots = sel.iter().map(|s| s.0).collect();
            self.form.cproj = Some(pr);
            match self.form.constraint_step(&self.scene, true) {
                Step::Done(k) => {
                    self.create_constraint(k);
                    // предвыбор израсходован — возвращаемся в режим выбора
                    let msg = self.form.message.take();
                    let ed = self.editing.take();
                    self.set_tool(Tool::Select);
                    self.form.message = msg;
                    self.editing = ed;
                }
                Step::Wait => {}
                Step::Err(e) => {
                    self.form.message = Some((false, e));
                    self.form.reset_input();
                }
            }
            return;
        }
        self.set_tool(t);
    }

    fn load_scene(&mut self, s: Scene) {
        self.scene = s;
        self.form.aux_base = None;
        self.form.pt_axis = None;
        self.sel.clear();
        self.selected_c = None;
        self.editing = None;
        self.form.reset_input();
        self.form.last_dim = None;
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        self.dirty = true;
        self.view2d.reset();
        let g = self.scene.evaluate();
        self.view3d.fit(&work_box(&g));
    }

    fn undo(&mut self) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.undo()) {
            self.restore(s);
        }
    }
    fn redo(&mut self) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.redo()) {
            self.restore(s);
        }
    }
    fn history_goto(&mut self, i: usize) {
        if let Some(s) = self.history.as_mut().and_then(|h| h.goto(i)) {
            self.restore(s);
        }
    }
    /// Восстановить состояние из истории (без запуска решателя — снимок уже согласован).
    fn restore(&mut self, s: Scene) {
        self.scene = s;
        self.sel.retain(|x| self.scene.get(x.0).is_some());
        self.selected_c = None;
        self.editing = None;
        self.conflicts.clear();
        self.lock = None;
        self.form.reset_input();
        self.form.name = self.scene.suggest_name(self.form.tool.result_kind());
        if self.form.aux_base.is_some_and(|b| self.scene.get(b).is_none()) {
            self.form.aux_base = None;
        }
    }

    // --- способ вращения

    /// Плоскость, перпендикулярно которой направлена ось вращения.
    fn rot_plane(&self) -> PlaneRef {
        let planes = self.planes();
        self.form.rot_plane.filter(|p| planes.contains(p)).unwrap_or(self.cur_plane())
    }
    fn rot_plane_ref(p: PlaneRef) -> RotPlane {
        match p {
            PlaneRef::Main(pr) => RotPlane::Main(pr),
            PlaneRef::Aux(id) => RotPlane::Aux(id),
        }
    }
    /// Точки, задающие преобразуемый объект: сама точка или точки, по которым объект
    /// построен (отрезок, прямая, плоскость по трём точкам, окружность, дуга, кривая по точкам).
    fn rot_points(&self, obj: Id) -> Result<Vec<Id>, String> {
        let o = self.scene.get(obj).ok_or("объект не найден")?;
        if o.def.kind() == Kind::Point {
            return Ok(vec![obj]);
        }
        if remap_def(&o.def, &|p| p).is_none() {
            return Err(format!(
                "{}: преобразуются точки и объекты, построенные по точкам (отрезок, прямая через две \
                 точки, плоскость по трём точкам, окружность или дуга по точкам, кривая по точкам)",
                o.name
            ));
        }
        let mut v: Vec<Id> = Vec::new();
        for p in o.def.deps() {
            if !v.contains(&p) {
                v.push(p);
            }
        }
        Ok(v)
    }
    /// Все точки всех вращаемых объектов (без повторов, в порядке выбора).
    fn rot_all_points(&self) -> Result<Vec<Id>, String> {
        let mut out: Vec<Id> = Vec::new();
        for &o in self.form.slots.iter().skip(1) {
            for p in self.rot_points(o)? {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }
    /// Имя повёрнутой точки: A → A₁ (A₁ → A₂…), первое свободное.
    fn rot_name(&self, n: &str) -> String {
        let base = n.trim_end_matches(|ch: char| ('₀'..='₉').contains(&ch));
        (1..=9)
            .map(|i| format!("{base}{}", crate::view2d::subscript(i)))
            .find(|c| !self.scene.objects.iter().any(|o| &o.name == c))
            .unwrap_or_else(|| format!("{base}*"))
    }
    /// Угол, при котором проекция объекта станет параллельной оси проекций
    /// (для точки — проекция ляжет на прямую через центр ∥ оси).
    fn rot_align_angle(&self) -> Option<f64> {
        let (&c, &obj) = (self.form.slots.first()?, self.form.slots.get(1)?);
        let g = self.scene.evaluate();
        let f = Self::rot_plane_ref(self.rot_plane()).frame(&g)?;
        let pts = self.rot_points(obj).ok()?;
        let pt = |id: Id| g.get(&id).and_then(|x| x.as_point());
        let (a, b) = if pts.len() == 1 { (pt(c)?, pt(pts[0])?) } else { (pt(pts[0])?, pt(pts[1])?) };
        align_angle(&f, a, b)
    }
    /// Предпросмотр вращения в диалоге: дуги для всех точек объекта.
    fn rot_preview(&self, geo: &HashMap<Id, Geo>) -> Vec<(Frame, V3, V3, f64)> {
        if self.form.tool != Tool::Rotate || self.form.slots.len() < 2 {
            return Vec::new();
        }
        let c = self.form.slots[0];
        let (Some(f), Some(pc), Ok(pts)) = (
            Self::rot_plane_ref(self.rot_plane()).frame(geo),
            geo.get(&c).and_then(|x| x.as_point()),
            self.rot_all_points(),
        ) else {
            return Vec::new();
        };
        pts.iter()
            .filter(|p| **p != c)
            .filter_map(|p| geo.get(p).and_then(|x| x.as_point()))
            .map(|pp| (f, pc, pp, self.form.rot_angle))
            .collect()
    }
    /// Копии объектов с преобразованными точками: `mk` задаёт определение новой точки
    /// по исходной, `fixed` — точки, остающиеся на месте. Общие вершины преобразуются
    /// один раз. Возвращает пары (имя исходного, новый объект).
    fn transform_copies(
        &mut self,
        objs: &[Id],
        fixed: &[Id],
        name: &dyn Fn(&Self, &str) -> String,
        mk: &dyn Fn(Id) -> Def,
    ) -> Result<Vec<(String, Id)>, String> {
        let mut all: Vec<Id> = Vec::new();
        for &o in objs {
            for p in self.rot_points(o)? {
                if !all.contains(&p) {
                    all.push(p);
                }
            }
        }
        let mut map: HashMap<Id, Id> = fixed.iter().map(|f| (*f, *f)).collect();
        for p in all {
            if map.contains_key(&p) {
                continue;
            }
            let n = name(self, &o_name(&self.scene, p));
            let color = self.scene.get(p).map(|o| o.color);
            let id = self.scene.add(n, mk(p));
            if let (Some(col), Some(o)) = (color, self.scene.get_mut(id)) {
                o.color = col;
            }
            map.insert(p, id);
        }
        let mut out = Vec::new();
        for &obj in objs {
            let src = self.scene.get(obj).cloned().unwrap();
            let result = match remap_def(&src.def, &|p| map[&p]) {
                Some(d) => {
                    let pts = self.rot_points(obj).unwrap_or_default();
                    let old_names: String = pts.iter().map(|p| o_name(&self.scene, *p)).collect();
                    let new_name = if src.name == old_names {
                        pts.iter().map(|p| o_name(&self.scene, map[p])).collect::<String>()
                    } else {
                        name(self, &src.name)
                    };
                    let id = self.scene.add(new_name, d);
                    if let Some(o) = self.scene.get_mut(id) {
                        o.color = src.color;
                    }
                    id
                }
                None => map[&obj],
            };
            out.push((src.name, result));
        }
        Ok(out)
    }

    fn finish_copies(&mut self, res: Vec<(String, Id)>, what: String) {
        let names: Vec<String> = res.iter().map(|(n, r)| format!("{n} → {}", o_name(&self.scene, *r))).collect();
        self.form.message = Some((true, format!("{}: {what}", names.join(", "))));
        self.form.reset_input();
        self.sel = res.into_iter().map(|(_, r)| (r, None)).collect();
        self.selected_c = None;
        self.dirty = true;
    }

    fn create_rotation(&mut self) {
        let spec = self.form.slot_spec();
        if self.form.slots.len() < spec.len() {
            self.form.message = Some((false, format!("Укажите: {}", spec[self.form.slots.len()].0.to_lowercase())));
            return;
        }
        let c = self.form.slots[0];
        let objs: Vec<Id> = self.form.slots[1..].to_vec();
        let plane = Self::rot_plane_ref(self.rot_plane());
        let angle = self.form.rot_angle;
        // центр остаётся на месте
        match self.transform_copies(&objs, &[c], &|a, n| a.rot_name(n), &|p| Def::PointRot { p, c, plane, angle }) {
            Ok(res) => {
                let what = format!(
                    "поворот на {}° вокруг оси ⊥ {} через {}",
                    fmt(angle),
                    self.plane_name(self.rot_plane()),
                    o_name(&self.scene, c)
                );
                self.finish_copies(res, what);
            }
            Err(e) => self.form.message = Some((false, e)),
        }
    }

    /// Способ совмещения: копии объектов плоскости, повёрнутые вместе с ней до положения,
    /// параллельного плоскости проекций (или обратно).
    fn create_alignment(&mut self) {
        let spec = self.form.slot_spec();
        if self.form.slots.len() < spec.len() {
            self.form.message = Some((false, format!("Укажите: {}", spec[self.form.slots.len()].0.to_lowercase())));
            return;
        }
        let n0 = spec.len() - 1;
        let plane = self.form.slots[0];
        let level = self.form.align_level.then(|| self.form.slots[1]);
        let objs: Vec<Id> = self.form.slots[n0..].to_vec();
        let (onto, flip, frac, back) = (self.form.align_onto, self.form.align_flip, self.form.align_frac, self.form.align_back);
        let name: &dyn Fn(&Self, &str) -> String = if back { &|a, n| a.rot_name(n) } else { &|a, n| a.align_name(n) };
        match self.transform_copies(&objs, &[], name, &|p| Def::PointAlign { p, plane, onto, level, flip, frac, back }) {
            Ok(res) => {
                let axis = match level {
                    Some(k) => format!(
                        "{} через {}",
                        match onto {
                            Proj::H => "горизонтали",
                            Proj::V => "фронтали",
                            Proj::W => "профильной прямой",
                        },
                        o_name(&self.scene, k)
                    ),
                    None => "следа".into(),
                };
                let what = if back {
                    format!("возврат из совмещения с {} (вокруг {axis}) на плоскость {}", onto.name(), o_name(&self.scene, plane))
                } else {
                    format!("совмещение с {} вокруг {axis} — натуральная величина", onto.name())
                };
                self.finish_copies(res, what);
            }
            Err(e) => self.form.message = Some((false, e)),
        }
    }

    /// Развёртка тела: ставится под чертежом, левее всего.
    fn create_unfold(&mut self, solid: Id) {
        let name = format!("{}₀", o_name(&self.scene, solid));
        let id = self.scene.add(name, Def::Unfold { solid, at: [0.0, 0.0] });
        let sc = self.scene.get(solid).map(|s| s.color).unwrap_or([0, 0, 0]);
        if let Some(o) = self.scene.get_mut(id) {
            o.color = sc;
        }
        match self.scene.place_unfold(id) {
            Ok(()) => {
                self.form.message = Some((true, format!("Развёртка {} — под чертежом; место — в свойствах", o_name(&self.scene, id))));
                self.select_one(id, None);
            }
            Err(e) => {
                self.form.message = Some((false, e));
                self.scene.remove_cascade(id);
            }
        }
        self.dirty = true;
    }

    /// Точки пересечения прямой с поверхностью — все сразу (вход, выход…).
    fn create_line_surf(&mut self) {
        let (line, surf) = match self.form.slots[..] {
            [l, s, ..] => (l, s),
            _ => return,
        };
        self.form.reset_input();
        let mut names = Vec::new();
        let mut last = None;
        for index in 0..8 {
            let def = Def::PointLS { line, surf, index };
            let id = self.scene.add(self.scene.suggest_name(Kind::Point), def);
            if matches!(self.scene.evaluate().get(&id), Some(Geo::Invalid(_))) {
                self.scene.remove_cascade(id);
                break;
            }
            names.push(o_name(&self.scene, id));
            last = Some(id);
        }
        let (ln, sn) = (o_name(&self.scene, line), o_name(&self.scene, surf));
        self.form.message = Some(match last {
            Some(id) => {
                self.select_one(id, None);
                (true, format!("{ln} ∩ {sn}: {}", names.join(", ")))
            }
            None => (false, format!("{ln} не пересекает {sn}")),
        });
        self.form.name = self.scene.suggest_name(Kind::Point);
        self.dirty = true;
    }

    /// Точка на поверхности: щелчок в поле задаёт одну её проекцию.
    fn point_surf_click(&mut self, c: &Click2D) {
        let Some(&surf) = self.form.slots.first() else {
            match c.obj {
                Some(id) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Surface) => {
                    self.form.slots.push(id);
                    self.form.message =
                        Some((true, "Щёлкните место точки в любом поле (внутри проекции поверхности).".into()));
                }
                _ => self.form.message = Some((false, "Сначала щёлкните поверхность".into())),
            }
            return;
        };
        let r = |v: f64| (v * 100.0).round() / 100.0;
        let def = Def::PointSurf { surf, proj: c.proj, uv: (r(c.uv.0), r(c.uv.1)), back: self.form.surf_back };
        let id = self.scene.add(self.form.name.clone(), def);
        if let Some(Geo::Invalid(e)) = self.scene.evaluate().get(&id) {
            self.form.message = Some((false, e.clone()));
            self.scene.remove_cascade(id);
            return;
        }
        let n = o_name(&self.scene, id);
        self.form.message = Some((true, format!("Точка {n} на {} — щёлкните ещё или Esc", o_name(&self.scene, surf))));
        self.form.name = self.scene.suggest_name(Kind::Point);
        self.dirty = true;
    }

    /// Имя совмещённой точки: A → A₀ (если занято — A₀₁, A₀₂…).
    fn align_name(&self, n: &str) -> String {
        let free = |c: &String| !self.scene.objects.iter().any(|o| &o.name == c);
        let first = format!("{n}₀");
        if free(&first) {
            return first;
        }
        (1..=9)
            .map(|i| format!("{n}₀{}", crate::view2d::subscript(i)))
            .find(free)
            .unwrap_or_else(|| format!("{n}₀*"))
    }

    fn delete_object(&mut self, id: Id) {
        self.scene.remove_cascade(id);
        self.sel.retain(|s| self.scene.get(s.0).is_some());
        self.form.reset_input();
        self.dirty = true;
    }

    fn create_object(&mut self) {
        if self.form.tool == Tool::Rotate {
            self.create_rotation();
            return;
        }
        if self.form.tool == Tool::Align {
            self.create_alignment();
            return;
        }
        if self.form.tool == Tool::LineSurf {
            self.create_line_surf();
            return;
        }
        let mut def = match self.form.build_object() {
            Ok(d) => d,
            Err(e) => {
                self.form.message = Some((false, e));
                return;
            }
        };
        if let Def::Spline { closed, .. } = &mut def {
            *closed = self.form.spline_closed;
        }
        self.form.spline_closed = false;
        let kind = def.kind();
        let id = self.scene.add(self.form.name.clone(), def);
        let name = self.scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
        let g = self.scene.evaluate();
        self.form.message = Some(match g.get(&id) {
            Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
            _ => (true, format!("Создан объект {name}")),
        });
        self.select_one(id, None);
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
        if let CKind::DirPts { line, p, q, .. } = kind {
            let uv = |id: Id| g.get(&id).and_then(|x| x.as_point()).map(|v| proj.uv(v));
            let i = proj.index();
            if let (Some(a), Some(b)) = (uv(p), uv(q))
                && (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
            {
                let (pn, qn) = (o_name(&self.scene, p), o_name(&self.scene, q));
                self.form.message = Some((
                    false,
                    format!(
                        "Проекции {} и {} совпадают — прямая через них не определена. \
                         Выберите другие точки или задайте ограничение в другом поле.",
                        crate::common::sub(&pn, i),
                        crate::common::sub(&qn, i)
                    ),
                ));
                return;
            }
            if let Some(l) = g.get(&line).and_then(|x| x.as_line()) {
                let (a, b) = (proj.uv(l.p), proj.uv(l.p + l.d));
                if (a.0 - b.0).hypot(a.1 - b.1) < 1e-9 * l.d.len().max(1.0) {
                    let ln = o_name(&self.scene, line);
                    self.form.message = Some((
                        false,
                        format!("Прямая {} проецируется в точку — направление не определено", crate::common::sub(&ln, i)),
                    ));
                    return;
                }
            }
        }
        if let (Some(m), Some(v)) = (constraints::measure(&kind, proj, &g), kind.value_mut()) {
            *v = (m * 100.0).round() / 100.0;
        }
        if let Some(dup) = constraints::duplicate(&self.scene, &kind, proj) {
            self.form.message = Some((false, "Такое ограничение уже наложено".into()));
            self.conflicts = vec![dup];
            return;
        }
        let value = kind.value();
        // что должно остаться на месте: две точки (∥/⊥ по точкам — поворачивается прямая),
        // первая из двух прямых (как в Onshape — подстраивается вторая)
        let keep_ids: Vec<Id> = match kind {
            CKind::DirPts { p, q, .. } => vec![p, q],
            CKind::Parallel { a, .. } | CKind::Perp { a, .. } => self.scene.get(a).map(|o| o.def.deps()).unwrap_or_default(),
            _ => vec![],
        };
        let keep: Vec<(Id, [bool; 3])> = keep_ids.into_iter().map(|i| (i, [true; 3])).collect();
        let mut id = 0;
        let res = self.apply_checked_keeping(
            |s| {
                id = s.add_constraint(kind, proj);
                id
            },
            &keep,
        );
        if let Err(e) = res {
            self.form.message = Some((false, e));
            return;
        }
        let text = self
            .scene
            .constraints
            .iter()
            .find(|c| c.id == id)
            .map(|c| constraints::describe(c, &self.scene))
            .unwrap_or_default();
        self.form.last_dim = value.is_some().then_some(id);
        // размер — сразу открыть поле ввода значения на чертеже (как в Onshape)
        if let Some(v) = value {
            self.editing = Some((id, fmt(v)));
        }
        self.dirty = true;
        self.form.message = Some((true, text));
    }

    /// Изменить систему ограничений с проверкой совместности. `f` вносит
    /// изменение и возвращает затронутое ограничение. Если после изменения
    /// ограничения невыполнимы (а до него выполнялись) — изменение отменяется,
    /// а конфликтующие ограничения подсвечиваются.
    fn apply_checked(&mut self, f: impl FnOnce(&mut Scene) -> Id) -> Result<(), String> {
        self.apply_checked_keeping(f, &[])
    }

    /// Как `apply_checked`; `keep` — точки, которые решатель по возможности не двигает.
    fn apply_checked_keeping(
        &mut self,
        f: impl FnOnce(&mut Scene) -> Id,
        keep: &[(Id, [bool; 3])],
    ) -> Result<(), String> {
        let before_ok = constraints::max_error(&self.scene) <= constraints::SATISFIED;
        let snapshot = self.scene.clone();
        let subject = f(&mut self.scene);
        self.dirty = true;
        if !before_ok {
            // система и так не выполнялась — проверять нечего
            self.conflicts.clear();
            return Ok(());
        }
        if let Some(solved) = constraints::try_solve_keeping(&self.scene, keep) {
            self.scene = solved;
            self.conflicts.clear();
            return Ok(());
        }
        let culprits = constraints::conflict_set(&self.scene, subject);
        let desc = |id: Id| {
            self.scene
                .constraints
                .iter()
                .find(|c| c.id == id)
                .map(|c| constraints::describe(c, &self.scene))
                .unwrap_or_default()
        };
        let what = desc(subject);
        let msg = if culprits.is_empty() {
            format!("«{what}» невыполнимо при остальных ограничениях — изменение отменено")
        } else {
            let list: Vec<String> = culprits.iter().map(|c| format!("«{}»", desc(*c))).collect();
            format!(
                "Конфликт: «{what}» противоречит {} — изменение отменено. \
                 Удалите или отключите одно из них.",
                list.join(", ")
            )
        };
        self.scene = snapshot;
        self.conflicts = culprits;
        Err(msg)
    }

    /// Изменить значение размера с проверкой совместности.
    fn set_dim_value(&mut self, cid: Id, v: f64) -> bool {
        let res = self.apply_checked(|s| {
            if let Some(c) = s.constraints.iter_mut().find(|c| c.id == cid)
                && let Some(x) = c.kind.value_mut()
            {
                *x = v;
            }
            cid
        });
        match res {
            Ok(()) => true,
            Err(e) => {
                self.form.message = Some((false, e));
                false
            }
        }
    }

    /// Включить / выключить ограничение с проверкой совместности.
    fn toggle_constraint(&mut self, cid: Id) {
        let enable = self.scene.constraints.iter().any(|c| c.id == cid && !c.enabled);
        let res = self.apply_checked(|s| {
            if let Some(c) = s.constraints.iter_mut().find(|c| c.id == cid) {
                c.enabled = !c.enabled;
            }
            cid
        });
        if let Err(e) = res {
            self.form.message = Some((false, e));
        } else if enable {
            self.form.message = Some((true, "Ограничение включено".into()));
        }
    }

    /// Анализ 3D: попытаться создать измерение по выбранным объектам.
    /// Возвращает true, если измерение создано.
    fn advance_measure(&mut self) -> bool {
        let Some(kind) = self.form.tool.measure() else { return false };
        let picks: Vec<(Id, Kind, bool)> = self
            .form
            .slots
            .iter()
            .filter_map(|id| {
                let o = self.scene.get(*id)?;
                Some((*id, o.def.kind(), matches!(o.def, Def::Segment { .. })))
            })
            .collect();
        match measure::step(kind, &picks) {
            MStep::Wait => false,
            MStep::Done(m) => {
                self.form.reset_input();
                let g = self.scene.evaluate();
                let bx = work_box(&g);
                match measure::eval(&m, &self.scene, &g, &bx) {
                    Some(r) => {
                        self.form.message = Some((true, r.text));
                        let same = |x: &Measure| x.kind == m.kind && x.a == m.a && x.b == m.b;
                        if !self.measures.iter().any(same) {
                            self.measures.push(m);
                        }
                        true
                    }
                    None => {
                        self.form.message = Some((false, "Не удалось измерить: геометрия не определена".into()));
                        false
                    }
                }
            }
            MStep::Err(e) => {
                self.form.message = Some((false, e));
                self.form.reset_input();
                false
            }
        }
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

    /// ∥/⊥ между осью дополнительной плоскости и проекцией прямой.
    /// ∥/⊥ между осью дополнительной плоскости и проекцией прямой (или прямой
    /// через проекции двух точек). Возвращает `true`, если выбор относится к доп.
    /// плоскости (обработан здесь).
    fn try_aux_align(&mut self, tool: Tool, picks: &[(Id, Option<Proj>)]) -> bool {
        let is_aux = |s: &Scene, id: Id| s.get(id).is_some_and(|o| matches!(o.def, Def::AuxProj { .. }));
        let Some(&(aux, aux_pr)) = picks.iter().find(|p| is_aux(&self.scene, p.0)) else { return false };
        self.form.reset_input();
        if !matches!(tool, Tool::Parallel | Tool::Perp) {
            self.form.message =
                Some((false, "К оси доп. плоскости применимы только параллельность и перпендикулярность".into()));
            return true;
        }
        let g = self.scene.evaluate();
        let Some(Geo::Aux(ag)) = g.get(&aux) else {
            self.form.message = Some((false, "Плоскость не определена".into()));
            return true;
        };
        let ag = **ag;
        let others: Vec<(Id, Option<Proj>)> = picks.iter().copied().filter(|p| p.0 != aux).collect();
        if others.iter().any(|p| p.0 == aux || is_aux(&self.scene, p.0)) {
            self.form.message = Some((false, "Укажите одну доп. плоскость и прямую (или две точки)".into()));
            return true;
        }
        // для π₄ от основной плоскости — проекции берутся в поле этой плоскости
        if ag.parent.is_none()
            && let Some((_, Some(pr))) = others.iter().find(|p| p.1.is_some_and(|pr| pr != ag.base))
        {
            let an = o_name(&self.scene, aux);
            self.form.message = Some((
                false,
                format!(
                    "Ось {an} лежит в поле {} — укажите проекции там, а не в поле {}",
                    ag.base.name(),
                    pr.name()
                ),
            ));
            return true;
        }
        let kind = |id: Id| self.scene.get(id).map(|o| o.def.kind());
        let wait = |me: &mut Self, msg: &str| {
            me.form.slots = picks.iter().map(|p| p.0).collect();
            me.form.slot_projs = picks.iter().map(|p| p.1).collect();
            me.form.cproj = aux_pr;
            me.form.message = Some((true, msg.into()));
        };
        let (line, to) = match others.iter().map(|p| kind(p.0)).collect::<Vec<_>>()[..] {
            [] => {
                wait(self, "Теперь щёлкните прямую (отрезок) или две точки");
                return true;
            }
            [Some(Kind::Point)] => {
                wait(self, "Щёлкните вторую точку");
                return true;
            }
            [Some(Kind::Linear)] => (others[0].0, None),
            [Some(Kind::Point), Some(Kind::Point)] => (others[0].0, Some(others[1].0)),
            _ => {
                self.form.message =
                    Some((false, "Ось доп. плоскости связывается с прямой (отрезком) или двумя точками".into()));
                return true;
            }
        };
        let deps = self.scene.dependents(aux);
        if deps.contains(&line) || to.is_some_and(|t| deps.contains(&t)) {
            self.form.message = Some((false, "Объект построен на этой плоскости — связь создала бы цикл".into()));
            return true;
        }
        let perp = tool == Tool::Perp;
        let mut al = AuxAlign { line, to, perp, flip: false };
        let Some((mut du, mut dv)) = align_dir(&al, &ag.base_frame, &g) else {
            self.form.message = Some((
                false,
                if to.is_some() {
                    "Проекции точек совпадают — направление не определено".into()
                } else {
                    "Прямая проецируется в точку — направление не определено".into()
                },
            ));
            return true;
        };
        if perp {
            (du, dv) = (-dv, du);
        }
        // ось сохраняет своё направление (а новые проекции — свою сторону)
        let (o0, o1) = (ag.base_frame.st(ag.frame.o3), ag.base_frame.st(ag.frame.o3 + ag.frame.eu));
        al.flip = du * (o1.0 - o0.0) + dv * (o1.1 - o0.1) < 0.0;
        let old = self.scene.objects.clone();
        // прямая и точки должны вычисляться раньше плоскости: переносим плоскость
        // и всё зависящее от неё в конец
        let pos = |s: &Scene, id: Id| s.objects.iter().position(|o| o.id == id);
        let ai = pos(&self.scene, aux).unwrap_or(0);
        if al.refs().iter().any(|r| pos(&self.scene, *r).is_some_and(|i| i > ai)) {
            let (mv, keep): (Vec<Object>, Vec<Object>) =
                self.scene.objects.drain(..).partition(|o| deps.contains(&o.id));
            self.scene.objects = keep;
            self.scene.objects.extend(mv);
        }
        if let Some(Object { def: Def::AuxProj { align, .. }, .. }) = self.scene.get_mut(aux) {
            *align = Some(al);
        }
        let g = self.scene.evaluate();
        if !matches!(g.get(&aux), Some(Geo::Aux(_))) {
            self.scene.objects = old;
            self.form.message = Some((false, "Не удалось выровнять ось".into()));
            return true;
        }
        let an = o_name(&self.scene, aux);
        self.form.message =
            Some((true, format!("Ось {an} {} {}", if perp { "⊥" } else { "∥" }, align_name(&self.scene, &al, None))));
        self.dirty = true;
        true
    }

    /// Выбор объекта щелчком (`proj` — проекция, если щёлкнули на эпюре).
    fn handle_pick(&mut self, picked: Option<Id>, proj: Option<Proj>) {
        let tool = self.form.tool;
        if tool == Tool::Select {
            self.selected_c = None;
            match picked {
                None => self.sel.clear(),
                Some(id) => match self.sel.iter().position(|s| s.0 == id) {
                    Some(i) if self.sel[i].1 == proj => {
                        self.sel.remove(i);
                    }
                    Some(i) => self.sel[i].1 = proj,
                    None => self.sel.push((id, proj)),
                },
            }
            return;
        }
        if tool.measure().is_some() {
            match picked {
                Some(id) if !self.form.slots.contains(&id) => {
                    self.form.slots.push(id);
                    self.form.message = None;
                    self.advance_measure();
                }
                Some(_) => {}
                None => self.form.reset_input(),
            }
            return;
        }
        if tool.is_constraint() {
            let Some(id) = picked else {
                if tool == Tool::Dimension && !self.form.slots.is_empty() {
                    self.advance_constraint(true);
                } else {
                    self.form.reset_input();
                }
                return;
            };
            if self.form.slots.contains(&id) {
                return;
            }
            let mut picks: Vec<(Id, Option<Proj>)> = self
                .form
                .slots
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, self.form.slot_projs.get(i).copied().flatten()))
                .collect();
            picks.push((id, proj));
            if self.try_aux_align(tool, &picks) {
                return;
            }
            let Some(pr) = proj else {
                self.form.message = Some((false, "Ограничения задаются на эпюре — щёлкните проекцию".into()));
                return;
            };
            if let Some(cp) = self.form.cproj
                && cp != pr
                && !self.form.slots.is_empty()
            {
                self.form.message = Some((
                    false,
                    format!(
                        "Ограничение не может связывать объекты разных полей эпюра: первый объект выбран в {}, \
                         этот — в {}",
                        cp.name(),
                        pr.name()
                    ),
                ));
                return;
            }
            if self.form.slots.contains(&id) {
                return;
            }
            self.form.cproj = Some(pr);
            self.form.message = None;
            self.form.slots.push(id);
            self.form.slot_projs.push(proj);
            self.advance_constraint(false);
            return;
        }
        let Some(id) = picked else { return };
        let Some(kind) = self.scene.get(id).map(|o| o.def.kind()) else { return };
        if tool == Tool::TrueLen {
            if kind == Kind::Linear {
                self.create_true_len(id, proj);
            } else {
                self.form.message = Some((false, "Щёлкните проекцию отрезка".into()));
            }
            return;
        }
        if tool == Tool::Align {
            let spec = self.form.slot_spec();
            let n0 = spec.len() - 1;
            let k = self.form.slots.len();
            if k < n0 {
                // плоскость, точка линии уровня
                if spec[k].1.contains(&kind) && !self.form.slots.contains(&id) {
                    self.form.slots.push(id);
                    self.form.message = None;
                } else {
                    self.form.message = Some((false, format!("Нужно указать: {}", spec[k].0.to_lowercase())));
                }
                return;
            }
            // объекты плоскости (можно и саму плоскость): щелчок добавляет, повторный — убирает
            if let Some(i) = self.form.slots[n0..].iter().position(|s| *s == id) {
                self.form.slots.remove(n0 + i);
            } else if let Err(e) = self.rot_points(id) {
                self.form.message = Some((false, e));
            } else {
                self.form.slots.push(id);
                self.form.message = Some((true, "Щёлкните ещё объекты плоскости или нажмите ✔ / Enter.".into()));
            }
            return;
        }
        if tool == Tool::Loft || (tool == Tool::Sweep && self.form.slots.len() >= 2) {
            // список сечений / дополнительные направляющие: щелчок добавляет, повторный — убирает
            if DIRX.contains(&kind) {
                match self.form.slots.iter().position(|s| *s == id) {
                    Some(i) if tool == Tool::Loft || i >= 2 => {
                        self.form.slots.remove(i);
                    }
                    Some(_) => {}
                    None => self.form.slots.push(id),
                }
            }
            return;
        }
        if matches!(tool, Tool::Prism | Tool::Pyramid) {
            if kind != Kind::Point {
                self.form.message = Some((false, "Щёлкайте точки".into()));
                return;
            }
            if !self.form.poly_closed {
                if self.form.slots.first() == Some(&id) && self.form.slots.len() >= 3 {
                    self.form.poly_closed = true;
                    let first = o_name(&self.scene, id);
                    self.form.message = Some((
                        true,
                        if tool == Tool::Prism {
                            format!("Основание замкнуто. Щёлкните вершину верхнего основания над {first} (боковое ребро).")
                        } else {
                            "Основание замкнуто. Щёлкните вершину пирамиды.".into()
                        },
                    ));
                } else if !self.form.slots.contains(&id) {
                    self.form.slots.push(id);
                    self.form.message = Some((
                        true,
                        if self.form.slots.len() >= 3 {
                            "Щёлкните следующую вершину основания или первую — замкнуть.".into()
                        } else {
                            "Щёлкните следующую вершину основания.".into()
                        },
                    ));
                }
                return;
            }
            if self.form.slots.contains(&id) {
                self.form.message = Some((false, "Вершина не может быть точкой основания".into()));
                return;
            }
            let base = self.form.slots.clone();
            let def = if tool == Tool::Prism { Def::Prism { base, top: id } } else { Def::Pyramid { base, apex: id } };
            let nid = self.scene.add(self.form.name.clone(), def);
            let name = o_name(&self.scene, nid);
            self.form.message = Some(match self.scene.evaluate().get(&nid) {
                Some(Geo::Invalid(e)) => (false, format!("{name}: {e}")),
                _ => (true, format!("Создан объект {name}")),
            });
            self.select_one(nid, None);
            self.form.reset_input();
            self.form.name = self.scene.suggest_name(Kind::Surface);
            self.dirty = true;
            return;
        }
        if tool == Tool::Unfold {
            if kind == Kind::Surface {
                self.create_unfold(id);
            } else {
                self.form.message = Some((false, "Щёлкните тело: призму, пирамиду, цилиндр или конус".into()));
            }
            return;
        }
        if matches!(tool, Tool::Spline | Tool::Bezier) {
            if kind != Kind::Point {
                return;
            }
            if self.form.slots.first() == Some(&id) && self.form.slots.len() >= 3 {
                // замкнуть: сплайн — признаком, Безье — повтором первой опорной точки
                if tool == Tool::Spline {
                    self.form.spline_closed = true;
                } else {
                    self.form.slots.push(id);
                }
                self.create_object();
            } else if !self.form.slots.contains(&id) {
                self.form.slots.push(id);
            }
            return;
        }
        // вращение: после центра и первого объекта щелчки добавляют / убирают объекты —
        // все поворачиваются вместе, общие вершины — один раз
        if tool == Tool::Rotate && self.form.slots.len() >= 2 {
            if ROT.contains(&kind) && id != self.form.slots[0] {
                if let Some(i) = self.form.slots.iter().position(|s| *s == id) {
                    if self.form.slots.len() > 2 {
                        self.form.slots.remove(i);
                    }
                } else {
                    self.form.slots.push(id);
                }
                self.form.refocus = true;
            }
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
                if tool == Tool::Rotate {
                    // сначала угол: ввод сразу в поле угла, ✔ / Enter — повернуть
                    self.form.message = Some((true, "Задайте угол (или «∥ оси») и нажмите ✔ / Enter.".into()));
                    self.form.refocus = true;
                } else if tool == Tool::Sweep {
                    self.form.message =
                        Some((true, "Щёлкните ещё направляющие или нажмите ✔ / Enter.".into()));
                } else {
                    self.create_object();
                }
            }
        } else if let Some((n, _)) = spec.get(self.form.slots.len()) {
            self.form.message = Some((false, format!("Нужно указать: {}", n.to_lowercase())));
        }
    }

    /// Щелчок на эпюре.
    fn handle_click_2d(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        if tool == Tool::AuxPlane {
            self.aux_click(c, geo);
            return;
        }
        if matches!(tool, Tool::Segment | Tool::Line) {
            self.segment_click(c, geo);
            return;
        }
        if tool == Tool::EpLine {
            self.ep_click(c);
            return;
        }
        if tool == Tool::PointSurf {
            self.point_surf_click(&c);
            return;
        }
        if tool != Tool::Point {
            self.handle_pick(c.obj, c.obj_proj);
            return;
        }
        // точка на прямой: щелчок по проекции прямой
        if let Some(id) = c.obj
            && let Some(o) = self.scene.get(id)
        {
            match o.def.kind() {
                Kind::Point => {
                    self.select_one(id, c.obj_proj);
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
                        self.form.message = Some((true, format!("Точка {pn} ∈ {ln} (в π₁ и π₂)")));
                        self.form.name = self.scene.suggest_name(Kind::Point);
                        self.form.pending = None;
                        self.select_one(pid, None);
                        self.dirty = true;
                        return;
                    }
                }
                _ => {}
            }
        }
        if let Some(id) = self.point_by_clicks(&c, geo) {
            self.select_one(id, None);
        }
    }

    /// Отрезок/прямая без диалога: точки берутся щелчком по проекциям или
    /// создаются двумя щелчками в разных полях; отрезки строятся цепочкой.
    fn segment_click(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let tool = self.form.tool;
        let pid = match c.obj {
            Some(id) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Point) => {
                self.form.pending = None;
                Some(id)
            }
            _ => self.point_by_clicks(&c, geo),
        };
        let Some(pid) = pid else { return };
        if self.form.slots.last() == Some(&pid) {
            return;
        }
        self.form.slots.push(pid);
        if self.form.slots.len() < 2 {
            self.form.message = None;
            return;
        }
        self.form.name = self.scene.suggest_name(tool.result_kind());
        self.create_object();
        self.sel.clear();
        if tool == Tool::Segment {
            // продолжаем ломаную от конца
            self.form.slots = vec![pid];
        }
    }

    /// Линия построения: щелчок по проекции точки — конец привязан к ней, по пустому
    /// месту — конец в этом месте чертежа.
    fn ep_click(&mut self, c: Click2D) {
        let pt = match (c.obj, c.obj_proj) {
            (Some(id), Some(pr)) if self.scene.get(id).is_some_and(|o| o.def.kind() == Kind::Point) => {
                EpPt::On(id, RotPlane::Main(pr))
            }
            _ => {
                let r = |v: f64| (v * 2.0).round() / 2.0;
                EpPt::Fixed([r(c.epure.0), r(c.epure.1)])
            }
        };
        let Some(a) = self.form.ep_first else {
            self.form.ep_first = Some(pt);
            self.form.message = None;
            return;
        };
        if a == pt {
            return;
        }
        let name = self.scene.suggest_name(Kind::Epure);
        let id = self.scene.add(name, Def::EpLine { a, b: pt, dashed: self.form.ep_dashed, ext: self.form.ep_ext });
        if let Some(o) = self.scene.get_mut(id) {
            o.color = [110, 110, 110];
        }
        // цепочкой — от конца
        self.form.ep_first = Some(pt);
        self.form.message = Some((true, format!("Линия {} построена (только на эпюре). Esc — завершить.", o_name(&self.scene, id))));
        self.dirty = true;
    }

    /// Метод прямоугольного треугольника на проекции отрезка `seg` в поле `pr`.
    fn create_true_len(&mut self, seg: Id, pr: Option<Proj>) {
        if !matches!(self.scene.get(seg).map(|o| &o.def), Some(Def::Segment { .. })) {
            self.form.message = Some((false, "Нужен отрезок (щёлкните проекцию отрезка)".into()));
            return;
        }
        let field = match self.cur_plane() {
            PlaneRef::Aux(a) if pr.is_none() => RotPlane::Aux(a),
            _ => RotPlane::Main(pr.unwrap_or(Proj::H)),
        };
        let sn = o_name(&self.scene, seg);
        let mut name = format!("|{sn}|");
        while self.scene.objects.iter().any(|o| o.name == name) {
            name.push('′');
        }
        let id = self.scene.add(name, Def::TrueLen { seg, field, flip: false });
        if let Some(col) = self.scene.get(seg).map(|o| o.color)
            && let Some(o) = self.scene.get_mut(id)
        {
            o.color = col;
        }
        let g = self.scene.evaluate();
        if let (Some(Geo::Segment(a, b)), Some(f)) = (g.get(&seg), field.frame(&g)) {
            let t = true_len_tri(&f, *a, *b, false);
            self.form.message = Some((
                true,
                format!("{sn}: натуральная величина {}, угол наклона к {} — {}°", fmt(t.len), self.field_name(field), fmt(t.angle)),
            ));
        }
        self.select_one(id, None);
        self.dirty = true;
    }

    fn field_name(&self, f: RotPlane) -> String {
        match f {
            RotPlane::Main(pr) => pr.name().to_string(),
            RotPlane::Aux(a) => o_name(&self.scene, a),
        }
    }

    /// Новая точка двумя щелчками в разных полях эпюра (первый — запоминается).
    fn point_by_clicks(&mut self, c: &Click2D, geo: &HashMap<Id, Geo>) -> Option<Id> {
        // по порядку «исходная (текущая) плоскость → вторая плоскость оси»
        if let Some((pa, pb)) = self.point_axis(geo) {
            let p = self.aux_point_click(c, pa, pb, geo)?;
            return Some(self.add_point_at(p));
        }
        let (a, b) = c.uv;
        let Some((pp, pa, pb)) = self.form.pending else {
            self.form.pending = Some((c.proj, a, b));
            return None;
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
            Some((x, y, z)) => Some(self.add_point_at(V3::new(x, y, z))),
            None => {
                self.form.pending = Some((c.proj, a, b));
                None
            }
        }
    }

    fn add_point_at(&mut self, p: V3) -> Id {
        let name = if self.form.tool == Tool::Point {
            self.form.name.clone()
        } else {
            self.scene.suggest_name(Kind::Point)
        };
        let id = self.scene.add(name, Def::Point { p });
        let n = o_name(&self.scene, id);
        self.form.message = Some((true, format!("Точка {n} ({}; {}; {})", fmt(p.x), fmt(p.y), fmt(p.z))));
        if self.form.tool == Tool::Point {
            self.form.name = self.scene.suggest_name(Kind::Point);
        }
        self.form.pending = None;
        self.dirty = true;
        id
    }

    // --- текущая плоскость и оси перехода

    fn cur_plane(&self) -> PlaneRef {
        match self.form.aux_base {
            Some(id) => PlaneRef::Aux(id),
            None => PlaneRef::Main(self.form.cur_main),
        }
    }
    fn set_cur_plane(&mut self, p: PlaneRef) {
        if p == self.cur_plane() {
            return;
        }
        match p {
            PlaneRef::Main(pr) => {
                self.form.aux_base = None;
                self.form.cur_main = pr;
            }
            PlaneRef::Aux(id) => self.form.aux_base = Some(id),
        }
        self.form.pt_axis = None;
        self.form.reset_input();
    }
    /// Все плоскости проекций сцены (для выбора текущей).
    fn planes(&self) -> Vec<PlaneRef> {
        let mut v = vec![PlaneRef::Main(Proj::H), PlaneRef::Main(Proj::V)];
        if self.settings.show_p3 {
            v.push(PlaneRef::Main(Proj::W));
        }
        v.extend(self.scene.objects.iter().filter(|o| o.def.kind() == Kind::Aux).map(|o| PlaneRef::Aux(o.id)));
        v
    }
    fn plane_name(&self, p: PlaneRef) -> String {
        match p {
            PlaneRef::Main(pr) => pr.name().to_string(),
            PlaneRef::Aux(id) => o_name(&self.scene, id),
        }
    }
    fn plane_index(&self, p: PlaneRef) -> u8 {
        match p {
            PlaneRef::Main(pr) => pr.index(),
            PlaneRef::Aux(id) => self.scene.aux_index(id),
        }
    }
    /// Базовая плоскость доп. плоскости.
    fn plane_parent(&self, id: Id) -> Option<PlaneRef> {
        match self.scene.get(id).map(|o| &o.def) {
            Some(Def::AuxProj { parent: Some(p), .. }) => Some(PlaneRef::Aux(*p)),
            Some(Def::AuxProj { base, .. }) => Some(PlaneRef::Main(*base)),
            _ => None,
        }
    }
    /// Оси перехода от текущей плоскости: пары (база, вторая плоскость).
    fn point_axes(&self) -> Vec<(PlaneRef, PlaneRef)> {
        use PlaneRef::*;
        let cur = self.cur_plane();
        let mut v = Vec::new();
        match cur {
            Main(Proj::H) => v.push((Main(Proj::H), Main(Proj::V))),
            Main(Proj::V) => {
                v.push((Main(Proj::H), Main(Proj::V)));
                if self.settings.show_p3 {
                    v.push((Main(Proj::V), Main(Proj::W)));
                }
            }
            Main(Proj::W) => v.push((Main(Proj::V), Main(Proj::W))),
            Aux(id) => v.extend(self.plane_parent(id).map(|p| (p, cur))),
        }
        for o in &self.scene.objects {
            if o.def.kind() == Kind::Aux && self.plane_parent(o.id) == Some(cur) {
                v.push((cur, Aux(o.id)));
            }
        }
        v
    }
    /// Выбранная ось перехода (по умолчанию — первая).
    fn point_axis(&self, geo: &HashMap<Id, Geo>) -> Option<(PlaneRef, PlaneRef)> {
        let axes: Vec<_> = self.point_axes().into_iter().filter(|a| self.axis_geom(a.0, a.1, geo).is_some()).collect();
        self.form.pt_axis.filter(|a| axes.contains(a)).or(axes.first().copied())
    }
    /// Все оси эпюра: пары смежных плоскостей (база, вторая).
    fn all_axes(&self, geo: &HashMap<Id, Geo>) -> Vec<(PlaneRef, PlaneRef)> {
        use PlaneRef::*;
        let mut v = vec![(Main(Proj::H), Main(Proj::V))];
        if self.settings.show_p3 {
            v.push((Main(Proj::V), Main(Proj::W)));
        }
        for o in self.scene.objects.iter().filter(|o| o.def.kind() == Kind::Aux) {
            if let Some(p) = self.plane_parent(o.id) {
                v.push((p, Aux(o.id)));
            }
        }
        v.retain(|a| self.axis_geom(a.0, a.1, geo).is_some());
        v
    }
    fn hl_plane(&self, p: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<HlPlane> {
        match p {
            PlaneRef::Main(pr) => Some(HlPlane::Main(pr)),
            PlaneRef::Aux(_) => self.plane_frame(p, geo).map(HlPlane::Aux),
        }
    }
    /// Открыть меню замены плоскостей: выделена ось текущей плоскости.
    fn open_plane_menu(&mut self, geo: &HashMap<Id, Geo>) {
        let axes = self.all_axes(geo);
        let cur = self.cur_plane();
        let pref = self.form.pt_axis.filter(|a| a.0 == cur || a.1 == cur);
        let i = pref
            .and_then(|p| axes.iter().position(|a| *a == p))
            .or_else(|| axes.iter().position(|a| a.1 == cur))
            .or_else(|| axes.iter().position(|a| a.0 == cur))
            .unwrap_or(0);
        let side = axes.get(i).map(|a| usize::from(a.1 == cur)).unwrap_or(0);
        self.plane_menu = Some((i, side));
    }
    /// Клавиши меню замены плоскостей: ↑↓ — ось, ←→ — плоскость, Enter — выбрать.
    fn plane_menu_keys(&mut self, ctx: &egui::Context, geo: &HashMap<Id, Geo>) {
        let Some((mut i, mut side)) = self.plane_menu else { return };
        let axes = self.all_axes(geo);
        if axes.is_empty() {
            self.plane_menu = None;
            return;
        }
        use egui::{Key, Modifiers as M};
        let (up, down, left, right, enter, close) = ctx.input_mut(|inp| {
            (
                inp.consume_key(M::NONE, Key::ArrowUp),
                inp.consume_key(M::NONE, Key::ArrowDown),
                inp.consume_key(M::NONE, Key::ArrowLeft),
                inp.consume_key(M::NONE, Key::ArrowRight),
                inp.consume_key(M::NONE, Key::Enter),
                inp.consume_key(M::NONE, Key::Escape) || inp.consume_key(M::NONE, Key::P),
            )
        });
        let n = axes.len();
        i = i.min(n - 1);
        if up {
            i = (i + n - 1) % n;
        }
        if down {
            i = (i + 1) % n;
        }
        if left || right {
            side = 1 - side;
        }
        self.plane_menu = Some((i, side));
        if enter {
            self.apply_plane_menu(axes[i], side);
        } else if close {
            self.plane_menu = None;
        }
    }
    fn apply_plane_menu(&mut self, axis: (PlaneRef, PlaneRef), side: usize) {
        let p = if side == 0 { axis.0 } else { axis.1 };
        self.set_cur_plane(p);
        self.form.pt_axis = Some(axis);
        self.plane_menu = None;
        self.form.message = Some((
            true,
            format!("Текущая плоскость {}, ось {}", self.plane_name(p), self.axis_label(axis.0, axis.1)),
        ));
    }
    /// Окно меню замены плоскостей.
    fn plane_menu_window(&mut self, ctx: &egui::Context, anchor: egui::Pos2, geo: &HashMap<Id, Geo>) {
        let Some((i, side)) = self.plane_menu else { return };
        let axes = self.all_axes(geo);
        let mut pick: Option<((PlaneRef, PlaneRef), usize)> = None;
        let mut close = false;
        egui::Area::new(egui::Id::unique("plane_menu"))
            .fixed_pos(anchor)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Замена плоскостей проекций");
                        if ui.small_button("✖").clicked() {
                            close = true;
                        }
                    });
                    ui.label(
                        RichText::new("↑↓ — ось, ←→ — плоскость, Enter — выбрать, Esc — закрыть")
                            .small()
                            .color(gray(110)),
                    );
                    ui.separator();
                    egui::Grid::new("plane_menu_grid").spacing([10.0, 4.0]).show(ui, |ui| {
                        for (k, a) in axes.iter().enumerate() {
                            use crate::view2d::subscript;
                            let cur = k == i;
                            let t = format!("x{}{}", subscript(self.plane_index(a.0)), subscript(self.plane_index(a.1)));
                            ui.label(if cur { RichText::new(t).strong() } else { RichText::new(t) });
                            for (sd, p) in [(0usize, a.0), (1, a.1)] {
                                let on = cur && sd == side;
                                let txt = if self.cur_plane() == p { format!("{} •", self.plane_name(p)) } else { self.plane_name(p) };
                                if ui.selectable_label(on, txt).clicked() {
                                    pick = Some((*a, sd));
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        if let Some((a, sd)) = pick {
            self.apply_plane_menu(a, sd);
        } else if close {
            self.plane_menu = None;
        }
    }
    fn axis_label(&self, a: PlaneRef, b: PlaneRef) -> String {
        use crate::view2d::subscript;
        format!(
            "x{}{} ({} / {})",
            subscript(self.plane_index(a)),
            subscript(self.plane_index(b)),
            self.plane_name(a),
            self.plane_name(b)
        )
    }
    fn plane_frame(&self, p: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<Frame> {
        match p {
            PlaneRef::Main(pr) => Some(Frame::main(pr)),
            PlaneRef::Aux(id) => match geo.get(&id) {
                Some(Geo::Aux(ag)) => Some(ag.frame),
                _ => None,
            },
        }
    }
    /// Ось между плоскостями `a` (база) и `b`: точка эпюра `o2`, направление `du`,
    /// `dv` — нормаль к оси в сторону поля `b`.
    fn axis_geom(&self, a: PlaneRef, b: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<Frame> {
        use PlaneRef::*;
        self.plane_frame(a, geo)?;
        match (a, b) {
            (Main(Proj::H), Main(Proj::V)) => Some(Frame { o2: (0.0, 0.0), du: (1.0, 0.0), dv: (0.0, -1.0), ..Frame::main(Proj::V) }),
            (Main(Proj::V), Main(Proj::W)) => Some(Frame { o2: (0.0, 0.0), du: (0.0, 1.0), dv: (1.0, 0.0), ..Frame::main(Proj::W) }),
            (_, Aux(_)) => self.plane_frame(b, geo),
            _ => None,
        }
    }

    /// Исходная (текущая) и вторая плоскость пары `a`–`b`.
    fn point_planes(&self, a: PlaneRef, b: PlaneRef) -> (PlaneRef, PlaneRef) {
        if self.cur_plane() == b { (b, a) } else { (a, b) }
    }

    /// Точка по двум щелчкам в паре плоскостей `a`–`b`: первый щелчок — положение
    /// проекции на исходной (текущей) плоскости, второй — на второй плоскости
    /// пары; он переносится на линию связи (важно лишь расстояние от оси).
    fn aux_point_click(&mut self, c: &Click2D, a: PlaneRef, b: PlaneRef, geo: &HashMap<Id, Geo>) -> Option<V3> {
        let (src, dst) = self.point_planes(a, b);
        let (fs, fd, ax) = (self.plane_frame(src, geo)?, self.plane_frame(dst, geo)?, self.axis_geom(a, b, geo)?);
        let snap = self.settings.snap;
        let rnd = |v: f64| if snap > 0.0 { (v / snap).round() * snap } else { v };
        let w = c.epure;
        let Some((_, e1)) = self.form.pending_aux else {
            let st = fs.st_of(w);
            self.form.pending_aux = Some((false, fs.epure((rnd(st.0), rnd(st.1)))));
            self.form.message = None;
            return None;
        };
        let along = |e: (f64, f64)| (e.0 - ax.o2.0) * ax.dv.0 + (e.1 - ax.o2.1) * ax.dv.1;
        let k = rnd(along(w)) - along(e1);
        let e2 = (e1.0 + ax.dv.0 * k, e1.1 + ax.dv.1 * k);
        let p = point_from_projections(&fs, e1, &fd, e2);
        let r = |v: f64| (v * 100.0).round() / 100.0;
        self.form.pending_aux = None;
        Some(V3::new(r(p.x), r(p.y), r(p.z)))
    }

    /// Базовая плоскость для новой дополнительной плоскости проекций:
    /// выбранная в диалоге дополнительная или None — основная по полю щелчка.
    fn aux_base(&self, geo: &HashMap<Id, Geo>) -> Option<(Id, crate::scene::AuxGeo)> {
        let id = self.form.aux_base?;
        match geo.get(&id) {
            Some(Geo::Aux(ag)) => Some((id, **ag)),
            _ => None,
        }
    }

    /// Инструмент «Дополнительная плоскость проекций»: две точки новой оси
    /// в поле базовой плоскости (π₁, π₂, π₃ или уже построенной π₄, π₅…).
    fn aux_click(&mut self, c: Click2D, geo: &HashMap<Id, Geo>) {
        let points: Vec<V3> = geo.values().filter_map(|g| g.as_point()).collect();
        let aux = self.aux_base(geo);
        // точка эпюра щелчка, с привязкой к проекциям точек
        let (w, field) = match aux {
            Some((_, ag)) => {
                let tol = 10.0 / self.view2d.scale as f64;
                let near = points
                    .iter()
                    .map(|p| ag.frame.epure_of(*p))
                    .map(|q| (q, (q.0 - c.epure.0).hypot(q.1 - c.epure.1)))
                    .filter(|x| x.1 < tol)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                (near.map(|x| x.0).unwrap_or(c.epure), None)
            }
            None => {
                if let (Some(id), Some(op)) = (c.obj, c.obj_proj)
                    && let Some(p) = geo.get(&id).and_then(|g| g.as_point())
                {
                    (Frame::main(op).epure_of(p), Some(op))
                } else {
                    (Frame::main(c.proj).epure(c.uv), Some(c.proj))
                }
            }
        };
        let Some(w0) = self.form.aux_first else {
            self.form.aux_first = Some(w);
            self.form.aux_field = field;
            self.form.message = None;
            return;
        };
        if field != self.form.aux_field
            && let (Some(a), Some(b)) = (self.form.aux_field, field)
        {
            self.form.message = Some((
                false,
                format!("Обе точки новой оси должны быть в одном поле ({}, а не {})", a.name(), b.name()),
            ));
            return;
        }
        if (w.0 - w0.0).hypot(w.1 - w0.1) < 1e-6 {
            return;
        }
        let (frame, base, parent, bname) = match aux {
            Some((pid, ag)) => (ag.frame, ag.base, Some(pid), o_name(&self.scene, pid)),
            None => {
                let pr = field.unwrap_or(Proj::H);
                (Frame::main(pr), pr, None, pr.name().to_string())
            }
        };
        let (p, q) = (frame.st_of(w0), frame.st_of(w));
        // новые проекции — по другую сторону оси от проекций на базовой плоскости
        let side = frame.auto_side(p, q, &points);
        let def = Def::AuxProj { base, parent, p: [p.0, p.1], q: [q.0, q.1], side, align: None };
        let id = self.scene.add(self.form.name.clone(), def);
        let n = o_name(&self.scene, id);
        self.form.message = Some((
            true,
            format!("Создана плоскость {n} ⊥ {bname}. Следующая будет строиться от {n} (база — в диалоге)."),
        ));
        self.form.name = self.scene.suggest_name(Kind::Aux);
        self.form.reset_input();
        // дальнейший перенос — от только что построенной плоскости
        self.form.aux_base = Some(id);
        self.select_one(id, None);
    }

    // -----------------------------------------------------------------------
    // Строка меню

    fn menu_bar(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        ui.horizontal(|ui| {
            let logo = self.logo.get_or_insert_with(|| {
                let n = LOGO_SIZE as usize;
                let img = egui::ColorImage::from_rgba_unmultiplied([n, n], LOGO_RGBA);
                ui.ctx().load_texture("logo", img, egui::TextureOptions::LINEAR)
            });
            ui.add(egui::Image::new((logo.id(), egui::vec2(20.0, 20.0))))
                .on_hover_text("Project Draft — начертательная геометрия");
            ui.label(RichText::new("Project Draft").strong());
            ui.separator();
            ui.menu_button("Файл", |ui| {
                if ui.button("Пример: пересечение прямой с плоскостью").clicked() {
                    self.load_scene(Scene::demo());
                }
                if ui.button("Пример: ограничения на эпюре").clicked() {
                    self.load_scene(Scene::demo_constraints());
                }
                if ui.button("Пример: поверхности").clicked() {
                    self.load_scene(Scene::demo_surfaces());
                }
                if ui.button("Пример: замена плоскостей проекций").clicked() {
                    self.load_scene(Scene::demo_aux());
                }
                if ui.button("Пример: дуги, эллипсоид, поверхности по сечениям").clicked() {
                    self.load_scene(Scene::demo_loft());
                }
                if ui.button("Пример: сечения и пересечения поверхностей").clicked() {
                    self.load_scene(Scene::demo_sections());
                }
                if ui.button("Пример: многогранники и развёртки").clicked() {
                    self.load_scene(Scene::demo_poly());
                }
                ui.separator();
                if ui.button("Новый (очистить)").clicked() {
                    self.load_scene(Scene::default());
                }
                ui.separator();
                let what = if self.settings.sheet_mode { "листа" } else { "эпюра" };
                if ui
                    .button(format!("Экспорт {what} в PDF…"))
                    .on_hover_text("Векторный PDF для печати: линии по ГОСТ 2.303, подписи чертёжным шрифтом. Печатайте в масштабе 100 %.")
                    .clicked()
                {
                    self.export_kind = "pdf";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui.button(format!("Экспорт {what} в SVG…")).on_hover_text("Векторный рисунок в мм: для печати, Inkscape, отчётов").clicked() {
                    self.export_kind = "svg";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui
                    .button(format!("Экспорт {what} в DXF…"))
                    .on_hover_text(
                        "Чертёж в формате DXF (AutoCAD R12), в мм; линии разложены по слоям по типам линий \
                         (MAIN, THIN, HIDDEN, CENTER, PHANTOM…). DWG — закрытый формат: откройте DXF в AutoCAD, \
                         nanoCAD или КОМПАС и сохраните как DWG.",
                    )
                    .clicked()
                {
                    self.export_kind = "dxf";
                    self.view2d.capture = true;
                    ui.close();
                }
                if ui.button("Лист и основная надпись…").clicked() {
                    self.sheet_win = true;
                    ui.close();
                }
                ui.separator();
                if ui.button("Экспорт / импорт JSON…").clicked() {
                    let s = serde_json::to_string_pretty(&self.scene).unwrap_or_default();
                    self.json = Some((s, None));
                }
            });
            ui.menu_button("Правка", |ui| {
                let (cu, cr) = self.history.as_ref().map_or((false, false), |h| (h.can_undo(), h.can_redo()));
                if ui.add_enabled(cu, egui::Button::new("Отменить").shortcut_text("Ctrl+Z")).clicked() {
                    self.undo();
                }
                if ui.add_enabled(cr, egui::Button::new("Повторить").shortcut_text("Ctrl+Y")).clicked() {
                    self.redo();
                }
            });
            ui.menu_button("Вид", |ui| {
                let s = &mut self.settings;
                if ui.checkbox(&mut s.dark, "Тёмная тема").changed() {
                    set_dark(s.dark);
                    ui.ctx().set_visuals(if s.dark { egui::Visuals::dark() } else { egui::Visuals::light() });
                }
                ui.checkbox(&mut s.sheet_mode, "Режим листа (ГОСТ)")
                    .on_hover_text("Чертёж на формате с рамкой и основной надписью: линии по ГОСТ 2.303, шрифт по ГОСТ 2.304, в масштабе листа");
                if ui.button("Лист и основная надпись…").clicked() {
                    self.sheet_win = true;
                    ui.close();
                }
                ui.separator();
                ui.checkbox(&mut s.show_p3, "Профильная плоскость π₃");
                ui.checkbox(&mut s.show_links, "Линии связи");
                ui.checkbox(&mut s.show_traces, "Следы плоскостей");
                ui.checkbox(&mut s.show_labels, "Подписи");
                ui.checkbox(&mut s.show_constraints, "Значки ограничений");
                ui.checkbox(&mut s.show_grid, "Сетка на эпюре");
                ui.checkbox(&mut s.show_generators, "Образующие поверхностей");
                ui.checkbox(&mut s.show_visibility, "Видимость на эпюре (невидимое — штрихом)")
                    .on_hover_text("Плоскости, заданные фигурой, и поверхности непрозрачны: закрытые ими участки линий рисуются штриховой линией");
                ui.checkbox(&mut s.show_competing, "Конкурирующие точки (две выбранные прямые)");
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
            ui.menu_button("Обучение", |ui| {
                let on = self.play.is_some();
                if ui
                    .selectable_label(on, "Пошаговый просмотр построения")
                    .on_hover_text("Объекты появляются по одному в порядке построения, с описанием каждого шага")
                    .clicked()
                {
                    self.play = if on { None } else { Some(Play { step: 1, playing: true, last: ui.ctx().input(|i| i.time) }) };
                    ui.close();
                }
                if ui.button("Задания…").clicked() {
                    self.tasks_win = true;
                    ui.close();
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
                     параллельность горизонтальных проекций A′B′ ∥ C′D′.",
                );
            });

            ui.separator();
            self.plane_combo(ui);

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
        // при узком окне панель прокручивается по горизонтали
        egui::ScrollArea::horizontal().id_salt("toolbar_scroll").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let (ul, rl) = match &self.history {
                    Some(h) => (h.undo_label().map(str::to_string), h.redo_label().map(str::to_string)),
                    None => (None, None),
                };
                let tip_u = format!("Отменить (Ctrl+Z){}", ul.as_ref().map(|l| format!("\n{l}")).unwrap_or_default());
                let tip_r = format!(
                    "Повторить (Ctrl+Y, Ctrl+Shift+Z){}",
                    rl.as_ref().map(|l| format!("\n{l}")).unwrap_or_default()
                );
                if ui.add_enabled_ui(ul.is_some(), |ui| icons::button(ui, Icon::Undo, false, &tip_u)).inner.clicked() {
                    self.undo();
                }
                if ui.add_enabled_ui(rl.is_some(), |ui| icons::button(ui, Icon::Redo, false, &tip_r)).inner.clicked() {
                    self.redo();
                }
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                for (gi, group) in Tool::GROUPS.iter().enumerate() {
                    if gi > 0 {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                    }
                    for &t in group.iter() {
                        let tip = format!("{}\n{}", t.title(), t.tip());
                        if icons::button(ui, t.icon(), self.form.tool == t, &tip).clicked() {
                            self.tool_clicked(t);
                        }
                    }
                }
            });
        });
    }

    /// Выбор текущей плоскости проекций (в строке меню).
    fn plane_combo(&mut self, ui: &mut egui::Ui) {
        let cur = self.cur_plane();
        let mut pick = cur;
        ui.label("Плоскость:");
        egui::ComboBox::from_id_salt("cur_plane")
            .width(110.0)
            .selected_text(RichText::new(self.plane_name(cur)).strong())
            .show_ui(ui, |ui| {
                for p in self.planes() {
                    let label = match p {
                        PlaneRef::Aux(id) => match self.plane_parent(id) {
                            Some(b) => format!("{} ⊥ {}", self.plane_name(p), self.plane_name(b)),
                            None => self.plane_name(p),
                        },
                        PlaneRef::Main(_) => self.plane_name(p),
                    };
                    ui.selectable_value(&mut pick, p, label);
                }
            })
            .response
            .on_hover_text(
                "Текущая плоскость проекций: от неё строятся новые доп. плоскости, \
                 точки строятся по её осям перехода. Новая доп. плоскость становится текущей. \
                 Клавиша P — меню замены плоскостей с выбором оси стрелками.",
            );
        if pick != cur {
            self.set_cur_plane(pick);
        }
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
            let sel = self.sel.iter().any(|s| s.0 == o.id);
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
                    if icons::eye(ui, o.visible)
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
                if ui.input(|i| i.modifiers.ctrl || i.modifiers.shift || i.modifiers.command) {
                    if let Some(i) = self.sel.iter().position(|s| s.0 == id) {
                        self.sel.remove(i);
                    } else {
                        self.sel.push((id, None));
                    }
                    self.selected_c = None;
                } else {
                    self.select_one(id, None);
                }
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

        ui.add_space(6.0);
        ui.separator();
        egui::CollapsingHeader::new(RichText::new(format!("Анализ 3D ({})", self.measures.len())).strong())
            .default_open(true)
            .show(ui, |ui| self.measure_list(ui, geo));

        ui.add_space(6.0);
        ui.separator();
        let n = self.history.as_ref().map_or(0, |h| h.len() - 1);
        egui::CollapsingHeader::new(RichText::new(format!("История ({n})")).strong())
            .default_open(false)
            .show(ui, |ui| self.history_list(ui));
    }

    fn history_list(&mut self, ui: &mut egui::Ui) {
        let Some(h) = &self.history else { return };
        let pos = h.pos();
        let mut go = None;
        // свежие операции — сверху
        let items: Vec<(usize, String)> = h.entries().map(|(i, l)| (i, l.to_string())).collect();
        for (i, label) in items.into_iter().rev() {
            let mut txt = RichText::new(&label);
            if i > pos {
                txt = txt.weak().italics(); // отменённые — можно повторить
            }
            let r = ui.selectable_label(i == pos, txt).on_hover_text("Вернуться к этому состоянию");
            if r.clicked() {
                go = Some(i);
            }
        }
        if let Some(i) = go {
            self.history_goto(i);
        }
    }

    fn measure_list(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        // измерения удалённых объектов исчезают
        let scene = &self.scene;
        self.measures
            .retain(|m| scene.get(m.a).is_some() && m.b.is_none_or(|b| scene.get(b).is_some()));
        if self.measures.is_empty() {
            ui.label(
                RichText::new("Натуральные величины: инструменты справа на панели. На эпюре не показываются.")
                    .weak(),
            );
            return;
        }
        let bx = work_box(geo);
        let mut delete = None;
        for (i, m) in self.measures.iter().enumerate() {
            let text = measure::eval(m, &self.scene, geo, &bx)
                .map(|r| r.text)
                .unwrap_or_else(|| "— не определено".into());
            ui.horizontal(|ui| {
                icons::small(
                    ui,
                    match m.kind {
                        MKind::Dist => Icon::MeasDist,
                        MKind::Angle => Icon::MeasAngle,
                        MKind::PointPlane => Icon::MeasPointPlane,
                        MKind::LinePlane => Icon::MeasLinePlane,
                        MKind::Planes => Icon::MeasPlanes,
                    },
                );
                ui.label(RichText::new(text).color(MEASURE_COLOR));
                if ui.small_button("✖").on_hover_text("Убрать").clicked() {
                    delete = Some(i);
                }
            });
        }
        if let Some(i) = delete {
            self.measures.remove(i);
        }
        if ui.small_button("Очистить анализ").clicked() {
            self.measures.clear();
        }
    }

    fn constraint_list(&mut self, ui: &mut egui::Ui, geo: &HashMap<Id, Geo>) {
        if self.scene.constraints.is_empty() {
            ui.label(RichText::new("Нет ограничений. Инструменты — на панели сверху, справа.").weak());
            return;
        }
        let mut delete = None;
        let mut sel = None;
        let mut toggle = None;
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
                    let mut txt = RichText::new(desc).color(col);
                    if self.conflicts.contains(&id) {
                        txt = RichText::new(format!("⚠ {}", txt.text()))
                            .color(red())
                            .background_color(themed(Color32::from_rgb(255, 225, 225), Color32::from_rgb(90, 35, 35)));
                    }
                    ui.selectable_label(self.selected_c == Some(id), txt)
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
                    toggle = Some(id);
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
            self.sel.clear();
        }
        if let Some(id) = toggle {
            self.toggle_constraint(id);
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
                (
                    inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                    inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                )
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
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .inner_margin(egui::Margin::same(8))
                    .corner_radius(6.0),
            )
            .show(ctx, |ui| {
                ui.set_width(280.0);
                ui.horizontal(|ui| {
                    if let Some(i) = icon {
                        icons::small(ui, i);
                    }
                    ui.label(
                        RichText::new(if tool == Tool::Select { "Свойства" } else { "Построение" }).weak(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("✖").color(red())))
                            .on_hover_text("Отмена (Esc)")
                            .clicked()
                        {
                            cancel = true;
                        }
                        if tool != Tool::Select
                            && ui
                                .add(egui::Button::new(RichText::new("✔").color(OK_COLOR)))
                                .on_hover_text("Применить (Enter)")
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
            themed(Color32::from_rgb(220, 235, 252), Color32::from_rgb(35, 55, 85))
        } else if active {
            themed(Color32::from_rgb(255, 248, 220), Color32::from_rgb(70, 60, 30))
        } else {
            gray(245)
        };
        let resp = egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, gray(200)))
            .corner_radius(3.0)
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.set_min_width(150.0);
                ui.label(txt.unwrap_or_else(|| if active { "▸ выберите…".into() } else { "—".into() }));
            })
            .response;
        if filled && resp.interact(egui::Sense::click()).on_hover_text("Щёлкните, чтобы очистить").clicked() {
            if (matches!(self.form.tool, Tool::Rotate | Tool::Sweep) && idx >= 2)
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

    fn tool_params(&mut self, ui: &mut egui::Ui) {
        let tool = self.form.tool;
        let before =
            (self.form.plane_mode, self.form.circle_mode, self.form.ruled_mode, self.form.surf_mode, self.form.arc_mode);
        match tool {
            Tool::Plane => {
                egui::ComboBox::from_id_salt("dlg_plane_mode")
                    .width(260.0)
                    .selected_text(self.form.plane_mode.title())
                    .show_ui(ui, |ui| {
                        for m in PlaneMode::ALL {
                            if m != PlaneMode::ThreePoints {
                                ui.selectable_value(&mut self.form.plane_mode, m, m.title());
                            }
                        }
                    });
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
                egui::ComboBox::from_id_salt("dlg_ruled_mode")
                    .width(260.0)
                    .selected_text(self.form.ruled_mode.title())
                    .show_ui(ui, |ui| {
                        for m in RuledMode::ALL {
                            ui.selectable_value(&mut self.form.ruled_mode, m, m.title());
                        }
                    });
            }
            Tool::NonRuled => {
                egui::ComboBox::from_id_salt("dlg_surf_mode")
                    .width(260.0)
                    .selected_text(self.form.surf_mode.title())
                    .show_ui(ui, |ui| {
                        for m in SurfMode::ALL {
                            ui.selectable_value(&mut self.form.surf_mode, m, m.title());
                        }
                    });
            }
            _ => {}
        }
        if self.form.tool == Tool::Plane && self.form.plane_mode == PlaneMode::ThreePoints {
            self.form.plane_mode = PlaneMode::PointLine;
        }
        if before
            != (self.form.plane_mode, self.form.circle_mode, self.form.ruled_mode, self.form.surf_mode, self.form.arc_mode)
        {
            self.form.reset_input();
        }
        if tool == Tool::AuxPlane {
            let cur = self.cur_plane();
            let mut pick = cur;
            ui.horizontal(|ui| {
                ui.label("Новая плоскость ⊥");
                egui::ComboBox::from_id_salt("dlg_aux_base")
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
                    });
            });
            if pick != cur {
                self.set_cur_plane(pick);
            }
        }
        if tool == Tool::PointSurf {
            ui.checkbox(&mut self.form.surf_back, "невидимая точка (дальняя от наблюдателя)")
                .on_hover_text("Одной проекции соответствуют две точки поверхности: ближняя (видимая) и дальняя");
        }
        if tool == Tool::EpLine {
            ui.checkbox(&mut self.form.ep_dashed, "штриховая");
            ui.checkbox(&mut self.form.ep_ext, "прямая — продолжить в обе стороны");
        }
        if tool == Tool::Align {
            let before = (self.form.align_level, self.form.align_onto);
            ui.horizontal(|ui| {
                ui.label("Совместить с");
                for pr in [Proj::H, Proj::V, Proj::W] {
                    ui.selectable_value(&mut self.form.align_onto, pr, pr.name());
                }
            });
            ui.horizontal(|ui| {
                ui.label("Ось");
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
            ui.checkbox(&mut self.form.align_back, "обратно: из совмещённого положения на плоскость")
                .on_hover_text("Точки, построенные в совмещённой плоскости (например, правильный многоугольник), \
                                возвращаются на исходную плоскость");
            ui.horizontal(|ui| {
                ui.label("Положение");
                let mut pct = self.form.align_frac * 100.0;
                if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %")).changed() {
                    self.form.align_frac = pct / 100.0;
                }
            });
        }
        if tool == Tool::Rotate {
            let cur = self.rot_plane();
            let mut pick = cur;
            let align = self.rot_align_angle();
            ui.horizontal(|ui| {
                ui.label("Ось вращения ⊥");
                egui::ComboBox::from_id_salt("dlg_rot_plane")
                    .width(120.0)
                    .selected_text(self.plane_name(cur))
                    .show_ui(ui, |ui| {
                        for p in self.planes() {
                            ui.selectable_value(&mut pick, p, self.plane_name(p));
                        }
                    });
            });
            if pick != cur {
                self.form.rot_plane = Some(pick);
            }
            ui.horizontal(|ui| {
                ui.label("Угол, °");
                reg(
                    &mut self.form.fields,
                    true,
                    ui.add(egui::DragValue::new(&mut self.form.rot_angle).speed(1.0).range(-360.0..=360.0)),
                );
                if ui
                    .add_enabled(align.is_some(), egui::Button::new("∥ оси"))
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
        }
        if matches!(tool, Tool::Point) {
            let axes = self.point_axes();
            if !axes.is_empty() {
                let cur = self.form.pt_axis.filter(|a| axes.contains(a)).unwrap_or(axes[0]);
                let mut pick = cur;
                ui.horizontal(|ui| {
                    ui.label("Ось перехода");
                    egui::ComboBox::from_id_salt("dlg_pt_axis")
                        .width(170.0)
                        .selected_text(self.axis_label(cur.0, cur.1))
                        .show_ui(ui, |ui| {
                            for a in &axes {
                                ui.selectable_value(&mut pick, *a, self.axis_label(a.0, a.1));
                            }
                        });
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
            if !matches!(tool, Tool::Rotate | Tool::Align | Tool::EpLine | Tool::TrueLen) {
                ui.label("Имя");
                reg(&mut self.form.fields, false, ui.add(egui::TextEdit::singleline(&mut self.form.name).desired_width(150.0)));
                ui.end_row();
            }
            if tool == Tool::CurveEq {
                ui.label("Готовая");
                let mut pick = None;
                egui::ComboBox::from_id_salt("dlg_eq_preset")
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
                    });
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
                ui.label("t от … до");
                ui.horizontal(|ui| {
                    for i in 0..2 {
                        reg(
                            &mut self.form.fields,
                            false,
                            ui.add(egui::TextEdit::singleline(&mut self.form.eq_t[i]).desired_width(78.0)),
                        );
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
                    .and_then(|(a, b)| {
                        eval_curve_eq(self.form.eq.each_ref().map(|s| s.as_str()), a, b, CURVE_EQ_SAMPLES)
                    });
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
                ui.label("Плоскость");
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
                    reg(
                        &mut self.form.fields,
                        true,
                        ui.add(egui::DragValue::new(&mut self.form.semi[i]).speed(0.5).range(0.1..=1000.0)),
                    );
                    ui.end_row();
                }
            }
            if tool == Tool::NonRuled && self.form.surf_mode == SurfMode::Torus {
                ui.label("r (трубки)");
                reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(&mut self.form.small).speed(0.25).range(0.1..=1000.0)));
                ui.end_row();
            }
            if tool == Tool::Plane && self.form.plane_mode == PlaneMode::Level {
                ui.label("Вид");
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
            if tool == Tool::Rotate && self.form.slots.len() >= 2 {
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
            Tool::Align => "Создаются копии A → A₀ в совмещённом положении: в поле плоскости проекций они \
                            в натуральную величину и следуют за исходными. На эпюре — пути точек (⊥ оси) и, \
                            для выбранной точки, построение радиуса прямоугольным треугольником. \
                            «Положение» — промежуточные положения при повороте (наглядно в 3D).",
            Tool::Rotate => "Плюс — против часовой стрелки на эпюре. Создаётся повёрнутая копия (A → A₁), \
                             она следует за исходным объектом.",
            Tool::Spline => "✔ / Enter — готово; щелчок по первой точке — замкнуть кривую.",
            Tool::Bezier => "Кривая проходит через первую и последнюю точки и касается опорной ломаной \
                             (на эпюре — штриховая). ✔ / Enter — готово; щелчок по первой точке — замкнуть.",
            Tool::Loft => "Сечения соединяются гладко (два — прямыми); все сечения — замкнутые или все \
                           незамкнутые. Порядок выбора — порядок сечений.",
            Tool::Sweep => "С одной направляющей сечение переносится параллельно; с несколькими — точки \
                            сечения у начал направляющих скользят по ним, остальные смещаются плавно. \
                            Начинайте направляющие на сечении.",
            Tool::CurveEq => "Переменная t; π — pi; функции sin, cos, tan, sqrt, exp, ln, abs, atan2…; \
                              степень — ^; умножение можно не писать: 2t, 25cos(t). Ось x — к началу координат O, \
                              y — к наблюдателю, z — вверх.",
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
                if ui.button("Удалить").clicked() {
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
        let o = self.scene.get_mut(id).unwrap();
        let mut changed = false;
        // угол повёрнутой точки: (старый, новый) — меняется у всех точек того же поворота
        let mut rot_edit: Option<(f64, f64)> = None;
        let mut align_edit: Option<(bool, f64)> = None;
        let mut true_shape: Option<Proj> = None;
        egui::Grid::new("props").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Имя");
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
                Def::Unfold { at, .. } => {
                    ui.label("Место на эпюре");
                    ui.horizontal(|ui| {
                        changed |= ui.add(egui::DragValue::new(&mut at[0]).speed(1.0).prefix("← ")).changed();
                        changed |= ui.add(egui::DragValue::new(&mut at[1]).speed(1.0).prefix("↓ ")).changed();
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
                    ui.label("Положение");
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
                    ui.label("Угол, °");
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
                    ui.label("Угол, °");
                    let old = *angle;
                    if reg(&mut self.form.fields, true, ui.add(egui::DragValue::new(angle).speed(1.0).range(-360.0..=360.0))).changed() {
                        changed = true;
                        rot_edit = Some((old, *angle));
                    }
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
                        ui.label("Ось");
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
                    ui.label("t от … до");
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
                }
                Some(Geo::Invalid(e)) => {
                    ui.label("Ошибка");
                    ui.colored_label(red(), e);
                    ui.end_row();
                }
                _ => {}
            }
        });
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

    /// Подсказка в строке состояния (учитывает выбор в режиме выбора).
    fn status_hint(&self) -> String {
        if self.form.tool == Tool::Select && !self.sel.is_empty() {
            let names: Vec<String> = self
                .sel
                .iter()
                .map(|(id, pr)| {
                    let n = o_name(&self.scene, *id);
                    match pr {
                        Some(p) => format!("{n} ({})", p.name()),
                        None => n,
                    }
                })
                .collect();
            return format!(
                "Выбрано: {}. Нажмите значок ограничения, чтобы наложить его на выбранное; \
                 щелчок по пустому месту — снять выбор.",
                names.join(", ")
            );
        }
        if self.editing.is_some() {
            return "Введите значение размера и нажмите Enter (Esc — оставить как есть).".into();
        }
        if matches!(self.form.tool, Tool::Parallel | Tool::Perp) && !self.form.slots.is_empty() {
            let kinds: Vec<Kind> =
                self.form.slots.iter().filter_map(|id| self.scene.get(*id).map(|o| o.def.kind())).collect();
            let pts = kinds.iter().filter(|k| **k == Kind::Point).count();
            let lines = kinds.len() - pts;
            let pr = self.form.cproj.map(|p| format!(" в поле {}", p.name())).unwrap_or_default();
            let t = self.form.tool.title();
            return match (lines, pts) {
                (1, 0) => format!("{t}: щёлкните вторую прямую — или две точки (прямая через них){pr}."),
                (1, 1) => format!("{t}: щёлкните вторую точку{pr} — прямая через две точки."),
                (0, 1) => format!("{t}: щёлкните вторую точку{pr}, затем прямую."),
                (0, 2) => format!("{t}: щёлкните прямую{pr} — она станет ∥/⊥ прямой через эти точки."),
                _ => format!("{t}: укажите объекты{pr}."),
            };
        }
        if matches!(self.form.tool, Tool::Point | Tool::Segment | Tool::Line)
            && self.form.slots.is_empty()
            && let Some((a, b)) = self.point_axis(&self.scene.evaluate())
        {
            let ax = self.axis_label(a, b);
            let (src, dst) = self.point_planes(a, b);
            return match self.form.pending_aux {
                None => format!(
                    "Точка по оси {ax}: щёлкните положение проекции на исходной плоскости {}.",
                    self.plane_name(src)
                ),
                Some(_) => format!(
                    "Теперь — положение на плоскости {}: щелчок переносится на линию связи (Esc — отмена).",
                    self.plane_name(dst)
                ),
            };
        }
        self.form.hint()
    }

    /// Начать редактирование значения размера на чертеже.
    fn start_edit(&mut self, cid: Id) {
        self.selected_c = Some(cid);
        self.sel.clear();
        if let Some(v) = self.scene.constraints.iter().find(|c| c.id == cid).and_then(|c| c.kind.value()) {
            self.editing = Some((cid, fmt(v)));
        }
    }

    /// Поле ввода значения размера прямо у его подписи на эпюре.
    fn dim_editor(&mut self, ctx: &egui::Context) {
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
        egui::Area::new(egui::Id::unique("dim_editor"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(text)
                                .desired_width(64.0)
                                .font(egui::TextStyle::Monospace),
                        );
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

    /// Параметры листа: формат, масштаб, положение и графы основной надписи.
    fn sheet_window(&mut self, ctx: &egui::Context) {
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

    fn overlay(&self, geo: &HashMap<Id, Geo>, bx: &crate::geom::Aabb) -> Overlay {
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
            placing: matches!(self.form.tool, Tool::Point | Tool::Dimension | Tool::Segment | Tool::Line),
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
                    [(a, side == 0), (b, side == 1)]
                        .into_iter()
                        .filter_map(|(p, on)| self.hl_plane(p, geo).map(|h| (h, on)))
                        .collect()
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
                        ok: !self.conflicts.contains(&c.id)
                            && constraints::error(c, geo).is_some_and(|e| e <= constraints::SATISFIED),
                        selected: self.selected_c == Some(c.id),
                        cid: c.id,
                    });
                }
            }
        }
        ov
    }

    /// Объекты, подсвечиваемые в видах.
    /// Шаги просмотра: видимые объекты в порядке построения.
    fn play_steps(&self) -> Vec<Id> {
        self.scene.objects.iter().filter(|o| o.visible).map(|o| o.id).collect()
    }

    /// Панель пошагового просмотра (над строкой состояния).
    fn play_panel(&mut self, ui: &mut egui::Ui) {
        let steps = self.play_steps();
        let n = steps.len();
        let now = ui.ctx().input(|i| i.time);
        let Some(p) = &mut self.play else { return };
        p.step = p.step.min(n);
        if p.playing {
            if now - p.last > 1.6 {
                p.step += 1;
                p.last = now;
                if p.step >= n {
                    p.step = n;
                    p.playing = false;
                }
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        }
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Пошаговый просмотр").strong());
            if ui.button("⏮").on_hover_text("К началу").clicked() {
                p.step = 0;
                p.playing = false;
            }
            if ui.button("◀").on_hover_text("Шаг назад (←)").clicked() {
                p.step = p.step.saturating_sub(1);
                p.playing = false;
            }
            let lbl = if p.playing { "⏸" } else { "▶" };
            if ui.button(lbl).on_hover_text("Воспроизведение (пробел)").clicked() {
                if !p.playing && p.step >= n {
                    p.step = 0;
                }
                p.playing = !p.playing;
                p.last = now;
            }
            if ui.button("▶|").on_hover_text("Шаг вперёд (→)").clicked() {
                p.step = (p.step + 1).min(n);
                p.playing = false;
            }
            if ui.button("⏭").on_hover_text("Всё построение").clicked() {
                p.step = n;
                p.playing = false;
            }
            let mut k = p.step;
            if ui.add(egui::Slider::new(&mut k, 0..=n).show_value(false)).changed() {
                p.step = k;
                p.playing = false;
            }
            ui.label(format!("шаг {} из {n}", p.step));
            ui.separator();
            let text = match p.step.checked_sub(1).and_then(|i| steps.get(i)).and_then(|id| self.scene.get(*id)) {
                Some(o) => format!("{} — {}", o.name, self.scene.describe(&o.def)),
                None => "исходное состояние: пустой эпюр".into(),
            };
            ui.label(RichText::new(text).color(themed(Color32::from_rgb(40, 90, 160), Color32::from_rgb(130, 180, 240))));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✕ Закрыть").clicked() {
                    close = true;
                }
            });
        });
        // клавиши: ← → и пробел
        let (left, right, space) = ui.ctx().input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::Space)));
        if ui.ctx().memory(|m| m.focused().is_none()) {
            if left {
                p.step = p.step.saturating_sub(1);
                p.playing = false;
            }
            if right {
                p.step = (p.step + 1).min(n);
                p.playing = false;
            }
            if space {
                p.playing = !p.playing;
                p.last = now;
            }
        }
        if close {
            self.play = None;
        }
    }

    /// Объекты, ещё не показанные при пошаговом просмотре, и текущий шаг.
    fn play_hidden(&self) -> (Vec<Id>, Option<Id>) {
        let Some(p) = &self.play else { return (vec![], None) };
        let steps = self.play_steps();
        let cur = p.step.checked_sub(1).and_then(|i| steps.get(i)).copied();
        (steps.into_iter().skip(p.step).collect(), cur)
    }

    /// Окно со списком заданий и текущим заданием.
    fn tasks_window(&mut self, ctx: &egui::Context) {
        use crate::tasks::TASKS;
        if self.tasks_win {
            let mut open = true;
            let mut start = None;
            egui::Window::new("Задания").open(&mut open).default_width(360.0).show(ctx, |ui| {
                ui.label("Выберите задание: загрузятся исходные данные. Постройте ответ любыми инструментами и нажмите «Проверить».");
                ui.separator();
                for (i, t) in TASKS.iter().enumerate() {
                    if ui.button(format!("{}. {}", i + 1, t.title)).on_hover_text(t.text).clicked() {
                        start = Some(i);
                    }
                }
            });
            if let Some(i) = start {
                self.start_task(i);
                open = false;
            }
            if !open {
                self.tasks_win = false;
            }
        }
        let Some(ts) = &self.task else { return };
        let t = &TASKS[ts.idx];
        let mut open = true;
        let (mut check, mut restart, mut hint, mut next) = (false, false, false, false);
        egui::Window::new(format!("Задание {}: {}", ts.idx + 1, t.title))
            .open(&mut open)
            .default_width(440.0)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 110.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(t.text).strong());
                if ts.hint {
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Подсказка: {}", t.hint)).italics());
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    check = ui.button("✔ Проверить").clicked();
                    hint = ui.button("Подсказка").clicked();
                    restart = ui.button("Начать заново").on_hover_text("Удалить построения и вернуть исходные данные").clicked();
                });
                if let Some(v) = &ts.verdict {
                    ui.separator();
                    for x in v {
                        let (mark, col) = if x.ok { ("✔", OK_COLOR) } else { ("✘", red()) };
                        let by = x.by.as_ref().map(|b| format!(" — объект {b}")).unwrap_or_default();
                        ui.colored_label(col, format!("{mark} {}{by}", x.what));
                    }
                    if v.iter().all(|x| x.ok) {
                        ui.colored_label(OK_COLOR, RichText::new("Задание решено верно!").strong());
                        if ts.idx + 1 < TASKS.len() {
                            next = ui.button("Следующее задание →").clicked();
                        }
                    } else {
                        ui.label("Не найдено объекта, совпадающего с ответом. Проверьте построение (допуск 1 мм).");
                    }
                }
            });
        let idx = ts.idx;
        if check {
            let geo = self.scene.evaluate();
            if let Some(ts) = &mut self.task {
                ts.verdict = Some(crate::tasks::check(t, &self.scene, &geo, &ts.given));
            }
        }
        if hint && let Some(ts) = &mut self.task {
            ts.hint = !ts.hint;
        }
        if restart {
            self.start_task(idx);
        }
        if next {
            self.start_task(idx + 1);
        }
        if !open {
            self.task = None;
        }
    }

    fn start_task(&mut self, i: usize) {
        let s = (crate::tasks::TASKS[i].build)();
        let given = s.objects.iter().map(|o| o.id).collect();
        self.load_scene(s);
        self.play = None;
        self.task = Some(TaskState { idx: i, given, verdict: None, hint: false });
    }

    fn highlighted(&self) -> Vec<Id> {
        let mut v: Vec<Id> = self.sel.iter().map(|s| s.0).collect();
        v.extend(self.form.slots.iter().copied());
        if let Some(c) = self.selected_c.and_then(|id| self.scene.constraints.iter().find(|c| c.id == id)) {
            v.extend(c.kind.refs());
        }
        v
    }
}

/// Шрифты: в стандартном шрифте egui буква π похожа на «п», поэтому π берётся
/// из DejaVu Sans (в файле — только этот знак, см. assets/fonts).
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let data = egui::FontData::from_static(include_bytes!("../assets/fonts/pi.ttf")).tweak(egui::FontTweak {
        // метрики DejaVu крупнее — подгоняем высоту строки к основному шрифту
        scale: 0.96,
        ..Default::default()
    });
    fonts.font_data.insert("pi".into(), std::sync::Arc::new(data));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&fam) {
            list.insert(0, "pi".into());
        }
    }
    ctx.set_fonts(fonts);
}

/// Сохранить текстовый файл: в браузере — скачиванием, в настольной версии —
/// в текущую папку.
fn save_text_file(name: &str, mime: &str, text: &str) -> Result<String, String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let err = |e: wasm_bindgen::JsValue| format!("{e:?}");
        let parts = js_sys::Array::new();
        parts.push(&wasm_bindgen::JsValue::from_str(text));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type(mime);
        let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts).map_err(err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
        let doc = web_sys::window().and_then(|w| w.document()).ok_or("нет документа")?;
        let a: web_sys::HtmlAnchorElement = doc.create_element("a").map_err(err)?.dyn_into().map_err(|_| "нет ссылки")?;
        a.set_href(&url);
        a.set_download(name);
        a.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(format!("Эпюр сохранён в {name} (папка загрузок браузера)"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mime;
        std::fs::write(name, text).map_err(|e| e.to_string())?;
        let path = std::fs::canonicalize(name).map(|p| p.display().to_string()).unwrap_or(name.into());
        Ok(format!("Эпюр сохранён в {path}"))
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
        if self.plane_menu.is_some() {
            let geo = self.scene.evaluate();
            self.plane_menu_keys(&ctx, &geo);
        } else if no_focus && self.editing.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::P)) {
            let geo = self.scene.evaluate();
            self.open_plane_menu(&geo);
        }
        if no_focus && self.editing.is_none() && self.plane_menu.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                if let Some(cid) = self.selected_c.take() {
                    self.scene.constraints.retain(|c| c.id != cid);
                    self.dirty = true;
                } else {
                    for (id, _) in std::mem::take(&mut self.sel) {
                        self.delete_object(id);
                    }
                }
            }
            let (redo, undo) = ctx.input_mut(|i| {
                let r = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
                (r, i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
            });
            if undo {
                self.undo();
            }
            if redo {
                self.redo();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                match self.form.tool {
                    Tool::Spline | Tool::Bezier | Tool::CurveEq | Tool::Loft => self.create_object(),
                    Tool::Sweep if self.form.slots.len() >= 2 => self.create_object(),
                    Tool::Align if self.form.slots.len() >= self.form.slot_spec().len() => self.create_object(),
                    Tool::Dimension => self.advance_constraint(true),
                    _ => {}
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.conflicts.clear();
                if self.form.busy() {
                    self.form.reset_input();
                } else if self.form.tool != Tool::Select {
                    self.set_tool(Tool::Select);
                } else {
                    self.sel.clear();
                    self.selected_c = None;
                }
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

        if self.form.aux_base.is_some_and(|b| self.scene.get(b).is_none_or(|o| o.def.kind() != Kind::Aux)) {
            self.form.aux_base = None;
        }

        // история: снимок после завершённого изменения
        {
            let now = ctx.input(|i| i.time);
            let pressed = ctx.input(|i| i.pointer.any_down()) || self.view2d.busy();
            let typing = ctx.memory(|m| m.focused().is_some()) || self.editing.is_some();
            let scene = &self.scene;
            let h = self.history.get_or_insert_with(|| crate::history::History::new(scene));
            if h.track(scene, now, !typing, pressed) {
                ctx.request_repaint_after(std::time::Duration::from_millis(1100));
            }
        }

        let geo = self.scene.evaluate();

        egui::Panel::top("menu")
            .frame(egui::Frame::new().fill(gray(238)).inner_margin(egui::Margin::symmetric(8, 4)))
            .show(ui, |ui| self.menu_bar(ui, &geo));
        egui::Panel::top("toolbar")
            .frame(egui::Frame::new().fill(gray(250)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(gray(238)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::small(ui, self.form.tool.icon());
                    ui.label(RichText::new(self.form.tool.title()).strong());
                    ui.label(RichText::new(self.status_hint()).color(themed(Color32::from_rgb(40, 90, 160), Color32::from_rgb(130, 180, 240))));
                    if let Some((good, msg)) = &self.form.message
                        && (self.form.tool.dialogless() || self.form.tool == Tool::Select)
                    {
                        ui.separator();
                        ui.colored_label(if *good { OK_COLOR } else { red() }, msg);
                    }
                });
            });
        if self.play.is_some() {
            egui::Panel::bottom("play")
                .frame(egui::Frame::new().fill(gray(246)).inner_margin(egui::Margin::symmetric(8, 4)))
                .show(ui, |ui| self.play_panel(ui));
        }
        egui::Panel::left("tree")
            .resizable(true)
            .default_size(250.0)
            .min_size(170.0)
            .max_size(600.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.feature_tree(ui, &geo));
            });

        let geo = self.scene.evaluate();
        let bx = work_box(&geo);
        let overlay = self.overlay(&geo, &bx);
        let (play_hidden, play_cur) = self.play_hidden();
        let hl = match (&self.play, play_cur) {
            (Some(_), Some(c)) => vec![c],
            (Some(_), None) => vec![],
            _ => self.highlighted(),
        };
        let mut dialog_anchor = egui::Pos2::ZERO;

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            dialog_anchor = rect.min + egui::vec2(10.0, 30.0);
            // разделитель между эпюром и 3D перетаскивается мышью
            let horiz = rect.width() >= rect.height() * 1.1;
            let total = if horiz { rect.width() } else { rect.height() };
            let min = 140.0f32.min(total / 2.0);
            let split = self.settings.split.clamp(0.0, 1.0);
            let start = if horiz { rect.min.x } else { rect.min.y };
            let mid = (start + total * split).clamp(start + min, start + total - min);
            let bar = if horiz {
                egui::Rect::from_min_max(egui::pos2(mid - 3.0, rect.min.y), egui::pos2(mid + 3.0, rect.max.y))
            } else {
                egui::Rect::from_min_max(egui::pos2(rect.min.x, mid - 3.0), egui::pos2(rect.max.x, mid + 3.0))
            };
            let (r2d, r3d) = if horiz {
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(mid - 1.0, rect.max.y)),
                    egui::Rect::from_min_max(egui::pos2(mid + 1.0, rect.min.y), rect.max),
                )
            } else {
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, mid - 1.0)),
                    egui::Rect::from_min_max(egui::pos2(rect.min.x, mid + 1.0), rect.max),
                )
            };
            ui.painter().rect_filled(rect, 0.0, gray(180));
            // пошаговый просмотр: ещё не построенное временно скрыто
            for id in &play_hidden {
                if let Some(o) = self.scene.get_mut(*id) {
                    o.visible = false;
                }
            }
            let out2 = self
                .view2d
                .show(ui, r2d, &mut self.scene, &geo, &bx, &self.settings, &hl, &overlay);
            let annos: Vec<measure::MResult> = self
                .measures
                .iter()
                .filter_map(|m| measure::eval(m, &self.scene, &geo, &bx))
                .collect();
            let p3 = self.view3d.show(ui, r3d, &self.scene, &geo, &bx, &self.settings, &hl, &annos);
            for id in &play_hidden {
                if let Some(o) = self.scene.get_mut(*id) {
                    o.visible = true;
                }
            }
            // разделитель — после видов, чтобы перехватывать мышь у их краёв
            let sresp = ui.interact(bar, ui.scope_id().with("view_split"), egui::Sense::drag());
            if sresp.hovered() || sresp.dragged() {
                ctx.set_cursor_icon(if horiz { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                ui.painter().rect_filled(bar.shrink2(egui::vec2(if horiz { 1.0 } else { 0.0 }, if horiz { 0.0 } else { 1.0 })), 0.0, with_alpha(SELECT_COLOR, 120));
            }
            if sresp.dragged()
                && let Some(pos) = sresp.interact_pointer_pos()
            {
                let v = if horiz { pos.x } else { pos.y };
                self.settings.split = ((v - start) / total).clamp(min / total, 1.0 - min / total);
            }
            if sresp.double_clicked() {
                self.settings.split = 0.5;
            }
            if let Some((id, pr)) = out2.moved {
                let mask = match pr {
                    Proj::H => [true, true, false],
                    Proj::V => [true, false, true],
                    Proj::W => [false, true, true],
                };
                self.lock = Some((id, mask));
                self.dirty = true;
            }
            if out2.axis_moved {
                self.dirty = true;
            }
            self.note_rects = out2.note_rects;
            if let Some(cid) = out2.note_double {
                self.start_edit(cid);
            } else if let Some(cid) = out2.note_click {
                self.selected_c = Some(cid);
                self.sel.clear();
            } else if let Some(c) = out2.click {
                self.handle_click_2d(c, &geo);
            } else if let Some(p) = p3 {
                self.handle_pick(p, None);
            }
        });

        // экспорт: снимок эпюра сделан при отрисовке
        if let Some(cap) = self.view2d.captured.take() {
            let (text, name, mime) = match self.export_kind {
                "svg" => (crate::export::to_svg(&cap), "epure.svg", "image/svg+xml"),
                "pdf" => (crate::export::to_pdf(&cap), "epure.pdf", "application/pdf"),
                _ => (crate::dxf::to_dxf(&cap), "epure.dxf", "application/dxf"),
            };
            self.form.message = Some(match save_text_file(name, mime, &text) {
                Ok(m) => (true, m),
                Err(e) => (false, format!("Не удалось сохранить {}: {e}", self.export_kind.to_uppercase())),
            });
        }

        let geo = self.scene.evaluate();
        self.dialog(&ctx, dialog_anchor, &geo);
        self.plane_menu_window(&ctx, dialog_anchor + egui::vec2(0.0, 0.0), &geo);
        self.dim_editor(&ctx);
        if self.dirty {
            ctx.request_repaint();
        }
        self.rename_window(&ctx);
        self.json_window(&ctx);
        self.sheet_window(&ctx);
        self.tasks_window(&ctx);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn id(app: &DgApp, name: &str) -> Id {
        app.scene.objects.iter().find(|o| o.name == name).unwrap().id
    }

    /// Совпавшие проекции точек: понятный отказ; вырожденное ограничение не мешает остальным.
    #[test]
    fn dir_pts_coincident_projections() {
        let mut app = DgApp { scene: Scene::demo_constraints(), ..Default::default() };
        let (ke, a, c) = (id(&app, "KE"), id(&app, "A"), id(&app, "C"));
        // C′ ≡ A′
        let pa = app.scene.evaluate()[&a].as_point().unwrap();
        if let Some(Object { def: Def::Point { p }, .. }) = app.scene.get_mut(c) {
            p.x = pa.x;
            p.y = pa.y;
        }
        let n = app.scene.constraints.len();
        app.set_tool(Tool::Parallel);
        for o in [ke, a, c] {
            app.handle_pick(Some(o), Some(Proj::H));
        }
        assert_eq!(app.scene.constraints.len(), n);
        assert!(app.form.message.as_ref().is_some_and(|m| m.1.contains("совпадают")));
        // в π₂ проекции различны — ограничение создаётся
        app.form.reset_input();
        for o in [ke, a, c] {
            app.handle_pick(Some(o), Some(Proj::V));
        }
        assert_eq!(app.scene.constraints.len(), n + 1, "{:?}", app.form.message);
        // вырожденное ограничение (точки совпали в поле) не останавливает решатель
        let mut s = Scene::demo_constraints();
        let (a, c, ke) = (
            s.objects.iter().find(|o| o.name == "A").unwrap().id,
            s.objects.iter().find(|o| o.name == "C").unwrap().id,
            s.objects.iter().find(|o| o.name == "KE").unwrap().id,
        );
        if let Some(Object { def: Def::Point { p }, .. }) = s.get_mut(c) {
            p.x = pa.x;
            p.y = pa.y;
        }
        s.constraints.clear();
        s.add_constraint(CKind::DirPts { line: ke, p: a, q: c, perp: false }, Proj::H);
        let ab = s.objects.iter().find(|o| o.name == "AB").unwrap().id;
        let len = s.add_constraint(CKind::Length { seg: ab, value: 77.0 }, Proj::H);
        constraints::solve(&mut s, &[]);
        let g = s.evaluate();
        let lc = s.constraints.iter().find(|x| x.id == len).unwrap();
        assert!(constraints::error(lc, &g).unwrap() <= constraints::SATISFIED);
    }

    /// Точка щелчками при нескольких плоскостях: сначала исходная плоскость, затем
    /// вторая; второй щелчок переносится на линию связи.
    #[test]
    fn ordered_point_clicks() {
        let click = |e: (f64, f64)| Click2D { obj: None, obj_proj: None, proj: Proj::H, uv: (0.0, 0.0), raw: (0.0, 0.0), epure: e };
        let p = V3::new(37.0, 21.0, 14.0);
        // пара π₁–π₄, текущая π₄: первый щелчок — в поле π₄
        let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
        let geo = app.scene.evaluate();
        let p4 = app.scene.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
        app.set_tool(Tool::Point);
        app.set_cur_plane(PlaneRef::Aux(p4));
        app.form.pt_axis = Some((PlaneRef::Main(Proj::H), PlaneRef::Aux(p4)));
        let Some(Geo::Aux(a4)) = geo.get(&p4) else { panic!() };
        let (f1, f4) = (a4.base_frame, a4.frame);
        let n0 = app.scene.objects.len();
        app.handle_click_2d(click(f4.epure_of(p)), &geo);
        assert_eq!(app.scene.objects.len(), n0);
        // второй щелчок — мимо линии связи (сдвиг вдоль оси): берётся только расстояние от оси
        let e = f1.epure_of(p);
        app.handle_click_2d(click((e.0 + f4.du.0 * 7.0, e.1 + f4.du.1 * 7.0)), &geo);
        let q = app.scene.objects.last().unwrap();
        let Def::Point { p: got } = q.def else { panic!() };
        assert!((got - p).len() < 0.6, "{got:?}");
        // пара π₁–π₂, текущая π₂: сначала π₂, затем π₁
        app.set_cur_plane(PlaneRef::Main(Proj::V));
        app.form.pt_axis = Some((PlaneRef::Main(Proj::H), PlaneRef::Main(Proj::V)));
        let (fh, fv) = (crate::scene::Frame::main(Proj::H), crate::scene::Frame::main(Proj::V));
        app.handle_click_2d(click(fv.epure_of(p)), &geo);
        let e = fh.epure_of(p);
        app.handle_click_2d(click((e.0 + 5.0, e.1)), &geo);
        let Def::Point { p: got } = app.scene.objects.last().unwrap().def else { panic!() };
        assert!((got - p).len() < 0.6, "{got:?}");
    }

    /// Способ вращения: отрезок AB вокруг горизонтально-проецирующей оси через A до
    /// положения ∥ оси x — во фронтальной проекции натуральная величина.
    #[test]
    fn rotate_segment_true_length() {
        let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
        let (a, ab) = (id(&app, "A"), id(&app, "AB"));
        app.set_tool(Tool::Rotate);
        app.handle_pick(Some(a), Some(Proj::H));
        app.handle_pick(Some(ab), Some(Proj::H));
        assert_eq!(app.form.slots, vec![a, ab], "{:?}", app.form.message);
        app.form.rot_angle = app.rot_align_angle().unwrap();
        app.create_object();
        let g = app.scene.evaluate();
        let b1 = id(&app, "B₁");
        let seg = app.scene.objects.iter().find(|o| o.name == "AB₁").expect("отрезок AB₁");
        assert!(matches!(seg.def, Def::Segment { .. }));
        let (pa, pb) = (g[&a].as_point().unwrap(), g[&b1].as_point().unwrap());
        let pb0 = g[&id(&app, "B")].as_point().unwrap();
        // y одинаковы (A′B₁′ ∥ x), z у B не изменилась, длина A″B₁″ = |AB|
        assert!((pa.y - pb.y).abs() < 1e-6);
        assert!((pb.z - pb0.z).abs() < 1e-9);
        let front = (pa.x - pb.x).hypot(pa.z - pb.z);
        assert!((front - (pb0 - pa).len()).abs() < 1e-6);
        // повторный поворот даёт B₂
        app.set_tool(Tool::Rotate);
        app.handle_pick(Some(a), Some(Proj::H));
        app.handle_pick(Some(b1), Some(Proj::H));
        app.form.rot_angle = 30.0;
        app.create_object();
        assert!(app.scene.objects.iter().any(|o| o.name == "B₂"));
    }

    /// Метод прямоугольного треугольника: гипотенуза — натуральная величина отрезка,
    /// угол — наклон к плоскости проекций; построение не попадает в 3D.
    #[test]
    fn right_triangle_method() {
        let (pa, pb) = (V3::new(10.0, 20.0, 5.0), V3::new(50.0, 40.0, 35.0));
        let (mut app, v) = pts_scene(&[("A", pa), ("B", pb)]);
        let ab = app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
        app.set_tool(Tool::TrueLen);
        app.handle_pick(Some(ab), Some(Proj::H));
        let t1 = app.scene.objects.last().unwrap();
        assert!(matches!(t1.def, Def::TrueLen { field: RotPlane::Main(Proj::H), .. }), "{:?}", app.form.message);
        assert_eq!(t1.name, "|AB|");
        assert_eq!(t1.def.kind(), Kind::Epure);
        let t1 = t1.id;
        app.handle_pick(Some(ab), Some(Proj::V));
        let t2 = app.scene.objects.last().unwrap().id;
        assert_eq!(o_name(&app.scene, t2), "|AB|′");
        let g = app.scene.evaluate();
        let d2 = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        let true_len = (pb - pa).len();
        for (t, dz, ang) in [(t1, 30.0, 30f64.atan2(40f64.hypot(20.0))), (t2, 20.0, 20f64.atan2(40f64.hypot(30.0)))] {
            let Some(Geo::Flat(segs, false)) = g.get(&t) else { panic!("{:?}", g.get(&t)) };
            assert_eq!(segs.len(), 3);
            // катет-проекция, катет Δ ⊥ ему, гипотенуза = |AB|
            let (proj, leg, hyp) = (segs[0], segs[1], segs[2]);
            assert!((d2(leg.0, leg.1) - dz).abs() < 1e-9);
            assert!((d2(hyp.0, hyp.1) - true_len).abs() < 1e-9);
            let (u, w) = ((proj.1.0 - proj.0.0, proj.1.1 - proj.0.1), (leg.1.0 - leg.0.0, leg.1.1 - leg.0.1));
            assert!((u.0 * w.0 + u.1 * w.1).abs() < 1e-9);
            let Def::TrueLen { seg, field, flip } = app.scene.get(t).unwrap().def else { panic!() };
            let Some(Geo::Segment(a, b)) = g.get(&seg) else { panic!() };
            let tri = true_len_tri(&field.frame(&g).unwrap(), *a, *b, flip);
            assert!((tri.angle - ang.to_degrees()).abs() < 1e-9 && (tri.len - true_len).abs() < 1e-9);
        }
        // следует за точками
        if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
            p.z = 5.0; // AB ∥ π₁: Δz = 0, угол 0, гипотенуза = проекция
        }
        let g = app.scene.evaluate();
        let Some(Geo::Flat(segs, _)) = g.get(&t1) else { panic!() };
        assert!(d2(segs[1].0, segs[1].1) < 1e-9 && (d2(segs[2].0, segs[2].1) - d2(segs[0].0, segs[0].1)).abs() < 1e-9);
    }

    /// Линии построения: концы — проекции точек (следуют за ними) или места эпюра,
    /// цепочкой; в 3D не строятся. Флажок «только на эпюре» у обычных объектов.
    #[test]
    fn construction_lines_epure_only() {
        let (mut app, v) = pts_scene(&[("A", V3::new(30.0, 20.0, 40.0)), ("B", V3::new(70.0, 10.0, 15.0))]);
        app.set_tool(Tool::EpLine);
        let click = |obj: Option<Id>, pr: Option<Proj>, w: (f64, f64)| Click2D {
            obj,
            obj_proj: pr,
            proj: Proj::H,
            uv: (0.0, 0.0),
            raw: (0.0, 0.0),
            epure: w,
        };
        app.handle_click_2d(click(Some(v[0]), Some(Proj::V), (0.0, 0.0)), &HashMap::new()); // A″
        app.handle_click_2d(click(None, None, (12.3, 40.1)), &HashMap::new()); // место
        app.handle_click_2d(click(Some(v[1]), Some(Proj::H), (0.0, 0.0)), &HashMap::new()); // B′
        let lines: Vec<&Object> = app.scene.objects.iter().filter(|o| matches!(o.def, Def::EpLine { .. })).collect();
        assert_eq!(lines.len(), 2, "{:?}", app.form.message);
        assert!(lines.iter().all(|o| o.def.kind() == Kind::Epure));
        assert!(matches!(lines[0].def, Def::EpLine { a: EpPt::On(x, RotPlane::Main(Proj::V)), b: EpPt::Fixed([12.5, 40.0]), .. } if x == v[0]));
        assert!(matches!(lines[1].def, Def::EpLine { a: EpPt::Fixed(_), b: EpPt::On(x, RotPlane::Main(Proj::H)), .. } if x == v[1]));
        let (l1, l2) = (lines[0].id, lines[1].id);
        // A″ = (−x, −z) на эпюре
        let g = app.scene.evaluate();
        let Some(Geo::Flat(s1, _)) = g.get(&l1) else { panic!() };
        assert_eq!(s1[0].0, (-30.0, -40.0));
        // точку двигаем — конец линии следует
        if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
            p.x = 90.0;
        }
        let g = app.scene.evaluate();
        let Some(Geo::Flat(s2, _)) = g.get(&l2) else { panic!() };
        assert_eq!(s2[0].1, (-90.0, 10.0));
        // Esc завершает цепочку
        assert!(app.form.busy());
        app.form.reset_input();
        assert!(!app.form.busy());
        // удаление точки удаляет привязанные линии
        app.scene.remove_cascade(v[0]);
        assert!(app.scene.get(l1).is_none() && app.scene.get(l2).is_some());
        // флажок «только на эпюре» сохраняется, старые файлы без него читаются
        app.scene.get_mut(v[1]).unwrap().hide3d = true;
        let js = serde_json::to_string(&app.scene).unwrap();
        let back: Scene = serde_json::from_str(&js).unwrap();
        assert!(back.get(v[1]).unwrap().hide3d);
        let old: Scene = serde_json::from_str(&js.replace(",\"hide3d\":true", "").replace(",\"hide3d\":false", "")).unwrap();
        assert!(!old.get(v[1]).unwrap().hide3d);
    }

    /// Способ совмещения: треугольник ABC плоскости общего положения совмещается с π₁
    /// вокруг горизонтального следа — A₀B₀C₀ в натуральную величину; другая сторона,
    /// промежуточное положение, линия уровня, обратный поворот.
    #[test]
    fn alignment_true_shape() {
        let (pa, pb, pc) = (V3::new(80.0, 10.0, 15.0), V3::new(40.0, 45.0, 50.0), V3::new(15.0, 20.0, 30.0));
        let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc)]);
        let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
        let ab = app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
        app.set_tool(Tool::Align);
        app.handle_pick(Some(al), Some(Proj::H)); // плоскость
        app.handle_pick(Some(al), Some(Proj::H)); // и она же — объект
        app.handle_pick(Some(ab), Some(Proj::H));
        assert_eq!(app.form.slots, vec![al, al, ab], "{:?}", app.form.message);
        app.create_object();
        let g = app.scene.evaluate();
        let p = |app: &DgApp, n: &str| app.scene.evaluate()[&id(app, n)].as_point().unwrap_or_else(|| panic!("{n}"));
        for n in ["A₀", "B₀", "C₀"] {
            assert!(p(&app, n).z.abs() < 1e-9, "{n} лежит в π₁");
        }
        let side = |app: &DgApp, x: &str, y: &str| (p(app, x) - p(app, y)).len();
        assert!((side(&app, "A₀", "B₀") - (pa - pb).len()).abs() < 1e-9);
        assert!((side(&app, "B₀", "C₀") - (pb - pc).len()).abs() < 1e-9);
        assert!((side(&app, "C₀", "A₀") - (pc - pa).len()).abs() < 1e-9);
        assert!(matches!(app.scene.get(id(&app, "α₀")).unwrap().def, Def::Plane3P { .. }));
        assert!(matches!(app.scene.get(id(&app, "A₀B₀")).unwrap().def, Def::Segment { .. }));
        assert!(matches!(g[&id(&app, "α₀")], Geo::Plane(pl, _) if pl.n.z.abs() > 1.0 - 1e-9));
        // точка на горизонтальном следе остаётся на месте; путь точки ⊥ следу в π₁
        let Geo::Plane(pl, _) = g[&al] else { panic!() };
        let (axis, _) = crate::scene::align_axis(pl, Proj::H, 0.0, false).unwrap();
        let a0 = p(&app, "A₀");
        let d = a0 - pa;
        assert!((d.x * axis.d.x + d.y * axis.d.y).abs() < 1e-9, "A′A₀′ ⊥ h₀");
        // другая сторона — зеркально относительно следа, натуральная величина та же
        let a0_small = a0;
        app.select_one(id(&app, "A₀"), None);
        for o in &mut app.scene.objects {
            if let Def::PointAlign { flip, .. } = &mut o.def {
                *flip = true;
            }
        }
        let a0f = p(&app, "A₀");
        assert!(a0f.z.abs() < 1e-9 && (a0f - a0_small).len() > 1.0);
        assert!((side(&app, "A₀", "B₀") - (pa - pb).len()).abs() < 1e-9);
        // половина поворота: точка на окружности вокруг следа, не в π₁
        for o in &mut app.scene.objects {
            if let Def::PointAlign { flip, frac, .. } = &mut o.def {
                *flip = false;
                *frac = 0.5;
            }
        }
        let half = p(&app, "A₀");
        let foot = axis.p + axis.d * axis.d.dot(pa - axis.p);
        assert!(half.z.abs() > 1.0 && ((half - foot).len() - (pa - foot).len()).abs() < 1e-9);

        // вокруг фронтали через B с π₂: совмещённые точки на фронтальной плоскости y = y_B
        let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc)]);
        let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
        app.set_tool(Tool::Align);
        app.form.align_onto = Proj::V;
        app.form.align_level = true;
        for id in [al, v[1], v[0], v[1], v[2]] {
            app.handle_pick(Some(id), Some(Proj::V));
        }
        app.create_object();
        assert!((p(&app, "B₀") - pb).len() < 1e-9, "B на оси — на месте");
        for n in ["A₀", "B₀", "C₀"] {
            assert!((p(&app, n).y - pb.y).abs() < 1e-9);
        }
        assert!(((p(&app, "A₀") - p(&app, "C₀")).len() - (pa - pc).len()).abs() < 1e-9);

        // обратная задача: точка в совмещённой плоскости возвращается на α
        let (mut app, v) = pts_scene(&[("A", pa), ("B", pb), ("C", pc), ("K", V3::new(50.0, 30.0, 0.0))]);
        let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
        app.set_tool(Tool::Align);
        app.form.align_back = true;
        app.handle_pick(Some(al), Some(Proj::H));
        app.handle_pick(Some(v[3]), Some(Proj::H));
        app.create_object();
        let k1 = p(&app, "K₁");
        assert!(pl.signed_dist(k1).abs() < 1e-9, "K₁ на плоскости α");
        // и совмещение K₁ снова даёт K
        app.set_tool(Tool::Align);
        app.form.align_back = false;
        app.handle_pick(Some(al), Some(Proj::H));
        app.handle_pick(Some(id(&app, "K₁")), Some(Proj::H));
        app.create_object();
        assert!((p(&app, "K₁₀") - V3::new(50.0, 30.0, 0.0)).len() < 1e-9);

        // плоскость уровня совмещать не нужно
        let (mut app, v) = pts_scene(&[("A", V3::new(0.0, 0.0, 10.0)), ("B", V3::new(10.0, 0.0, 10.0)), ("C", V3::new(0.0, 10.0, 10.0))]);
        let al = app.scene.add("α".into(), Def::Plane3P { a: v[0], b: v[1], c: v[2] });
        let a0 = app.scene.add("A₀".into(), Def::PointAlign { p: v[0], plane: al, onto: Proj::H, level: None, flip: false, frac: 1.0, back: false });
        assert!(matches!(app.scene.evaluate().get(&a0), Some(Geo::Invalid(e)) if e.contains("параллельна")));
    }

    /// Инструменты позиционных задач: сечение, прямая ∩ поверхность (все точки сразу),
    /// пересечение поверхностей, натуральная величина сечения.
    #[test]
    fn surface_position_tools() {
        let (mut app, p) = pts_scene(&[
            ("O", V3::new(0.0, 0.0, 30.0)),
            ("A", V3::new(-40.0, 0.0, 20.0)),
            ("B", V3::new(40.0, 0.0, 40.0)),
            ("C", V3::new(0.0, 30.0, 30.0)),
            ("D", V3::new(-50.0, 2.0, 31.0)),
            ("E", V3::new(50.0, 3.0, 29.0)),
        ]);
        app.scene.add("Σ".into(), Def::Sphere { c: p[0], r: 20.0 });
        let sph = id(&app, "Σ");
        let pl = build(&mut app, Tool::Plane3, &[p[1], p[2], p[3]]);
        let sec = build(&mut app, Tool::SurfPlane, &[sph, pl]);
        let g = app.scene.evaluate();
        assert!(matches!(&g[&sec], Geo::Curves(v) if v.len() == 1 && v[0].1), "{:?}", app.form.message);
        // прямая DE протыкает сферу — две точки
        let de = build(&mut app, Tool::Segment, &[p[4], p[5]]);
        let before = app.scene.objects.len();
        build(&mut app, Tool::LineSurf, &[de, sph]);
        assert_eq!(app.scene.objects.len(), before + 2, "{:?}", app.form.message);
        let g = app.scene.evaluate();
        for o in &app.scene.objects[before..] {
            let q = g[&o.id].as_point().unwrap();
            assert!(((q - V3::new(0.0, 0.0, 30.0)).len() - 20.0).abs() < 0.3);
        }
        // натуральная величина сечения из свойств: сечение большого круга сферы — окружность R = 20
        app.scene.add("m₀".into(), Def::SectionTrue { sect: sec, onto: Proj::H, flip: false });
        let g = app.scene.evaluate();
        let Geo::Flat(segs, _) = &g[&id(&app, "m₀")] else { panic!() };
        let len: f64 = segs.iter().map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).sum();
        let Geo::Curves(c) = &g[&sec] else { panic!() };
        let r = len / std::f64::consts::TAU;
        assert!((r - crate::sections::poly_len(&c[0].0, true) / std::f64::consts::TAU).abs() < 1e-6);
    }

    /// Призма и пирамида щелчками, развёртка: площадь развёртки = площадь поверхности тела;
    /// сечение пирамиды и точки на ней работают как с поверхностью.
    #[test]
    fn polyhedra_and_unfold() {
        let (mut app, p) = pts_scene(&[
            ("A", V3::new(0.0, 0.0, 0.0)),
            ("B", V3::new(40.0, 0.0, 0.0)),
            ("C", V3::new(20.0, 30.0, 0.0)),
            ("S", V3::new(20.0, 10.0, 40.0)),
            ("A₁", V3::new(5.0, 5.0, 30.0)),
            ("D", V3::new(-10.0, 10.0, 20.0)),
            ("E", V3::new(50.0, 12.0, 18.0)),
        ]);
        app.set_tool(Tool::Pyramid);
        for id in [p[0], p[1], p[2], p[0], p[3]] {
            app.handle_pick(Some(id), Some(Proj::H));
        }
        let pyr = app.scene.objects.last().unwrap().id;
        let g = app.scene.evaluate();
        let Some(Geo::Poly(pg)) = g.get(&pyr) else { panic!("{:?}", app.form.message) };
        assert_eq!((pg.faces.len(), pg.edges().len()), (4, 6));
        app.set_tool(Tool::Prism);
        for id in [p[0], p[1], p[2], p[0], p[4]] {
            app.handle_pick(Some(id), Some(Proj::H));
        }
        let pr = app.scene.objects.last().unwrap().id;
        let g = app.scene.evaluate();
        let Some(Geo::Poly(pp)) = g.get(&pr) else { panic!("{:?}", app.form.message) };
        assert_eq!((pp.faces.len(), pp.edges().len()), (5, 9));
        // развёртки
        for solid in [pyr, pr] {
            app.set_tool(Tool::Unfold);
            app.handle_pick(Some(solid), Some(Proj::H));
            let u = app.scene.objects.last().unwrap().id;
            let g = app.scene.evaluate();
            let (Some(Geo::Sheet(sh)), Some(Geo::Poly(pg))) = (g.get(&u), g.get(&solid)) else {
                panic!("{:?}", app.form.message)
            };
            let area: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() / 2.0).sum();
            assert!((sh.area() - area).abs() < 1e-6 * area, "{} {area}", sh.area());
            // под чертежом: ниже поля π₁
            assert!(sh.outline.iter().all(|(a, b)| a.1 > 30.0 && b.1 > 30.0));
        }
        // прямая через пирамиду — две точки
        let de = build(&mut app, Tool::Segment, &[p[5], p[6]]);
        let before = app.scene.objects.len();
        build(&mut app, Tool::LineSurf, &[de, pyr]);
        assert_eq!(app.scene.objects.len(), before + 2, "{:?}", app.form.message);
    }

    fn pts_scene(pts: &[(&str, V3)]) -> (DgApp, Vec<Id>) {
        let mut s = Scene::default();
        let ids = pts.iter().map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p })).collect();
        (DgApp { scene: s, ..Default::default() }, ids)
    }
    fn build(app: &mut DgApp, tool: Tool, picks: &[Id]) -> Id {
        app.set_tool(tool);
        for id in picks {
            app.handle_pick(Some(*id), Some(Proj::H));
        }
        if !app.form.slots.is_empty() {
            app.create_object();
        }
        let o = app.scene.objects.last().unwrap();
        assert!(!picks.contains(&o.id), "объект не создан: {:?}", app.form.message);
        o.id
    }

    /// Окружность по центру, точке и плоскости; дуги через три точки и по центру.
    #[test]
    fn circles_and_arcs() {
        let (c, a, b) = (V3::new(50.0, 30.0, 20.0), V3::new(80.0, 30.0, 40.0), V3::new(50.0, 60.0, 20.0));
        let (mut app, v) = pts_scene(&[("O", c), ("A", a), ("B", b)]);
        let r = (a - c).len();
        let nrm = (a - c).cross(b - c).normalized();
        app.form.circle_mode = CircleMode::CenterPoint;
        let k = build(&mut app, Tool::Circle, &v);
        let g = app.scene.evaluate();
        let (pts, closed) = g[&k].as_path().unwrap();
        assert!(closed && (pts[0] - a).len() < 1e-9);
        for p in &pts {
            assert!(((*p - c).len() - r).abs() < 1e-9 && (*p - c).dot(nrm).abs() < 1e-9);
        }
        // дуга по центру: от A до луча OB — четверть окружности (OA ⊥ OB), большая — три четверти
        app.form.arc_mode = ArcMode::Center;
        let arc = build(&mut app, Tool::Arc, &v);
        let len = |app: &DgApp, id: Id| {
            let (p, _) = app.scene.evaluate()[&id].as_path().unwrap();
            (p.windows(2).map(|w| (w[1] - w[0]).len()).sum::<f64>(), p[0], p[p.len() - 1])
        };
        let (l, p0, p1) = len(&app, arc);
        assert!((l - r * std::f64::consts::FRAC_PI_2).abs() < 0.01 * r, "{l}");
        assert!((p0 - a).len() < 1e-9 && (p1 - (c + (b - c).normalized() * r)).len() < 1e-9);
        if let Def::ArcC { big, .. } = &mut app.scene.get_mut(arc).unwrap().def {
            *big = true;
        }
        let (l2, _, p2) = len(&app, arc);
        assert!((l2 - r * 1.5 * std::f64::consts::PI).abs() < 0.01 * r && (p2 - p1).len() < 1e-9, "{l2}");
        // дуга через три точки проходит через среднюю
        let m = c + ((a - c).normalized() * -1.0 + nrm * 0.0) * r; // диаметрально противоположная A
        let (mut app, v) = pts_scene(&[("A", a), ("M", (a + m) * 0.5 + (b - c).normalized() * r), ("C", m)]);
        app.form.arc_mode = ArcMode::ThreePoints;
        let arc = build(&mut app, Tool::Arc, &v);
        let g = app.scene.evaluate();
        let (p, closed) = g[&arc].as_path().unwrap();
        let mid = g[&v[1]].as_point().unwrap();
        assert!(!closed && (p[0] - a).len() < 1e-9 && (p[p.len() - 1] - m).len() < 1e-9);
        assert!(p.iter().map(|q| (*q - mid).len()).fold(f64::INFINITY, f64::min) < 0.05 * r);
        // вторая точка с другой стороны — дуга идёт через неё (другая половина окружности)
        if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
            *p = (a + m) * 0.5 - (b - c).normalized() * r;
        }
        let g = app.scene.evaluate();
        let (p, _) = g[&arc].as_path().unwrap();
        let mid = g[&v[1]].as_point().unwrap();
        assert!(p.iter().map(|q| (*q - mid).len()).fold(f64::INFINITY, f64::min) < 0.05 * r);
    }

    /// Сфера через точку и эллипсоид.
    #[test]
    fn sphere_through_point_and_ellipsoid() {
        let (mut app, v) = pts_scene(&[("O", V3::new(50.0, 40.0, 30.0)), ("A", V3::new(50.0, 40.0, 55.0))]);
        app.form.surf_mode = SurfMode::SphereCP;
        let sph = build(&mut app, Tool::NonRuled, &v);
        let g = app.scene.evaluate();
        let Some(Geo::Surface(sg)) = g.get(&sph) else { panic!() };
        assert!(sg.points().all(|p| ((*p - V3::new(50.0, 40.0, 30.0)).len() - 25.0).abs() < 1e-9));
        app.form.surf_mode = SurfMode::Ellipsoid;
        app.set_tool(Tool::NonRuled);
        app.form.semi = [40.0, 20.0, 10.0];
        app.handle_pick(Some(v[0]), Some(Proj::H));
        let e = app.scene.objects.last().unwrap().id;
        assert!(matches!(app.scene.get(e).unwrap().def, Def::Ellipsoid { .. }), "{:?}", app.form.message);
        let g = app.scene.evaluate();
        let Some(Geo::Surface(sg)) = g.get(&e) else { panic!() };
        for p in sg.points() {
            let d = *p - V3::new(50.0, 40.0, 30.0);
            assert!(((d.x / 40.0).powi(2) + (d.y / 20.0).powi(2) + (d.z / 10.0).powi(2) - 1.0).abs() < 1e-9);
        }
    }

    /// Поверхность по трём сечениям-окружностям и кинематическая поверхность
    /// по одной и по двум направляющим.
    #[test]
    fn loft_and_sweep() {
        let mut s = Scene::default();
        let mut circ = Vec::new();
        for (i, (z, r)) in [(10.0, 20.0), (30.0, 35.0), (50.0, 15.0)].iter().enumerate() {
            let c = s.add(format!("O{i}"), Def::Point { p: V3::new(50.0, 40.0, *z) });
            circ.push(s.add(format!("k{i}"), Def::Circle { c, axis: Axis::Z, r: *r }));
        }
        let mut app = DgApp { scene: s, ..Default::default() };
        let loft = build(&mut app, Tool::Loft, &circ);
        let g = app.scene.evaluate();
        let Some(Geo::Surface(sg)) = g.get(&loft) else { panic!("{:?}", g.get(&loft)) };
        assert!(sg.closed_u && !sg.ruled);
        let rad = |p: V3| (p.x - 50.0).hypot(p.y - 40.0);
        let nv = sg.nv();
        for col in &sg.grid {
            assert!((rad(col[0]) - 20.0).abs() < 1e-6 && (col[0].z - 10.0).abs() < 1e-9);
            assert!((rad(col[nv - 1]) - 15.0).abs() < 1e-6 && (col[nv - 1].z - 50.0).abs() < 1e-9);
            // проходит через среднее сечение
            assert!(col.iter().any(|p| (p.z - 30.0).abs() < 1e-9 && (rad(*p) - 35.0).abs() < 1e-6));
        }
        // повторный щелчок убирает сечение
        app.set_tool(Tool::Loft);
        app.handle_pick(Some(circ[0]), Some(Proj::H));
        app.handle_pick(Some(circ[1]), Some(Proj::H));
        app.handle_pick(Some(circ[0]), Some(Proj::H));
        assert_eq!(app.form.slots, vec![circ[1]]);
        app.create_object();
        assert!(app.form.message.as_ref().is_some_and(|m| !m.0));

        // кинематическая: сечение — отрезок AB, направляющие из A и из B
        let (a, b) = (V3::new(80.0, 20.0, 10.0), V3::new(20.0, 20.0, 10.0));
        let (a2, b2) = (V3::new(80.0, 60.0, 40.0), V3::new(30.0, 50.0, 20.0));
        let (mut app, v) = pts_scene(&[("A", a), ("B", b), ("A₂", a2), ("B₂", b2)]);
        app.scene.add("AB".into(), Def::Segment { a: v[0], b: v[1] });
        let ab = app.scene.objects.last().unwrap().id;
        let ga = app.scene.add("g".into(), Def::Segment { a: v[0], b: v[2] });
        let gb = app.scene.add("h".into(), Def::Segment { a: v[3], b: v[1] }); // задом наперёд
        // одна направляющая — параллельный перенос
        app.set_tool(Tool::Sweep);
        app.handle_pick(Some(ab), Some(Proj::H));
        app.handle_pick(Some(ga), Some(Proj::H));
        assert_eq!(app.form.slots.len(), 2, "не строится сразу — можно добавить направляющие");
        app.create_object();
        let sw1 = app.scene.objects.last().unwrap().id;
        let g = app.scene.evaluate();
        let Some(Geo::Surface(sg)) = g.get(&sw1) else { panic!("{:?}", app.form.message) };
        let last = sg.nv() - 1;
        assert!((sg.grid[0][last] - a2).len() < 1e-6);
        assert!((sg.grid[sg.nu() - 1][last] - (b + (a2 - a))).len() < 1e-6);
        // две направляющие: концы сечения скользят по обеим
        let sw2 = build(&mut app, Tool::Sweep, &[ab, ga, gb]);
        assert!(matches!(&app.scene.get(sw2).unwrap().def, Def::SurfSweep { guides, .. } if guides.len() == 2));
        let g = app.scene.evaluate();
        let Some(Geo::Surface(sg)) = g.get(&sw2) else { panic!() };
        let (nu, last) = (sg.nu(), sg.nv() - 1);
        assert!((sg.grid[0][last] - a2).len() < 1e-6 && (sg.grid[nu - 1][last] - b2).len() < 1e-6);
        for j in 0..=last {
            let t = j as f64 / last as f64;
            assert!((sg.grid[0][j] - (a + (a2 - a) * t)).len() < 1e-6);
            assert!((sg.grid[nu - 1][j] - (b + (b2 - b) * t)).len() < 1e-6);
        }
    }

    /// Кривая Безье по щелчкам: проходит через крайние точки, касается опорной ломаной,
    /// следует за опорными точками; щелчок по первой точке замыкает кривую.
    #[test]
    fn bezier_by_clicks() {
        let mut s = Scene::default();
        let pa = V3::new(80.0, 10.0, 10.0);
        let pb = V3::new(60.0, 50.0, 60.0);
        let pc = V3::new(30.0, 50.0, 60.0);
        let pd = V3::new(10.0, 10.0, 20.0);
        let v: Vec<Id> = [("A", pa), ("B", pb), ("C", pc), ("D", pd)]
            .iter()
            .map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p }))
            .collect();
        let mut app = DgApp { scene: s, ..Default::default() };
        app.set_tool(Tool::Bezier);
        for id in &v {
            app.handle_pick(Some(*id), Some(Proj::V));
        }
        app.create_object();
        let b = app.scene.objects.last().unwrap();
        assert!(matches!(&b.def, Def::Bezier { pts } if *pts == v), "{:?}", app.form.message);
        let bid = b.id;
        let g = app.scene.evaluate();
        let (pts, closed) = g[&bid].as_path().unwrap();
        assert!(!closed);
        assert!((pts[0] - pa).len() < 1e-9 && (pts[pts.len() - 1] - pd).len() < 1e-9);
        // кубическая: B(1/2) = (A + 3B + 3C + D) / 8; касательная в начале ∥ AB
        let mid = pts[pts.len() / 2];
        assert!((mid - (pa + pb * 3.0 + pc * 3.0 + pd) * 0.125).len() < 1e-9);
        let t0 = (pts[1] - pts[0]).normalized();
        assert!((t0 - (pb - pa).normalized()).len() < 0.05);
        // перемещение опорной точки меняет кривую
        if let Def::Point { p } = &mut app.scene.get_mut(v[1]).unwrap().def {
            p.z = 0.0;
        }
        let g2 = app.scene.evaluate();
        assert!((g2[&bid].as_path().unwrap().0[pts.len() / 2] - mid).len() > 1.0);
        // замыкание щелчком по первой точке
        app.set_tool(Tool::Bezier);
        for id in [v[0], v[1], v[2], v[0]] {
            app.handle_pick(Some(id), Some(Proj::V));
        }
        let b2 = app.scene.objects.last().unwrap();
        assert!(matches!(&b2.def, Def::Bezier { pts } if pts.len() == 4 && pts[3] == v[0]));
        assert!(app.scene.evaluate()[&b2.id].as_path().is_some());
        assert!(app.scene.describe(&b2.def).contains("Безье 3-й степени"), "{}", app.scene.describe(&b2.def));
    }

    /// Кривая по уравнениям: винтовая линия из готовых, проверка формул, отсчёт от точки.
    #[test]
    fn curve_by_equations() {
        let mut app = DgApp { scene: Scene::default(), ..Default::default() };
        app.set_tool(Tool::CurveEq);
        assert_eq!(app.form.eq[0], EQ_PRESETS[0].1[0], "по умолчанию — винтовая линия");
        app.create_object();
        let h = app.scene.objects.last().expect("винтовая линия").id;
        let g = app.scene.evaluate();
        let (pts, closed) = g[&h].as_path().unwrap();
        assert!(!closed);
        // все точки на цилиндре R = 25 с осью (50, 40), шаг 4·2π
        for p in &pts {
            assert!(((p.x - 50.0).hypot(p.y - 40.0) - 25.0).abs() < 1e-9);
        }
        assert!((pts[0] - V3::new(75.0, 40.0, 10.0)).len() < 1e-9);
        assert!((pts[pts.len() - 1].z - (10.0 + 16.0 * std::f64::consts::PI)).abs() < 1e-9);
        // замкнутая окружность распознаётся
        app.set_tool(Tool::CurveEq);
        app.form.set_eq_preset(2);
        app.create_object();
        let c = app.scene.objects.last().unwrap().id;
        assert!(app.scene.evaluate()[&c].as_path().unwrap().1, "окружность замкнута");
        // ошибка в формуле — объект не создаётся
        let n = app.scene.objects.len();
        app.set_tool(Tool::CurveEq);
        app.form.eq[1] = "40 + sin(".into();
        app.create_object();
        assert_eq!(app.scene.objects.len(), n);
        assert!(app.form.message.as_ref().is_some_and(|m| !m.0 && m.1.starts_with("y(t)")), "{:?}", app.form.message);
        app.form.eq_t = ["0".into(), "t".into()];
        app.form.eq[1] = "0".into();
        app.create_object();
        assert_eq!(app.scene.objects.len(), n);
        // отсчёт от точки: кривая следует за точкой
        let o = app.scene.add("O".into(), Def::Point { p: V3::new(10.0, 20.0, 30.0) });
        app.set_tool(Tool::CurveEq);
        app.form.eq = ["10cos(t)".into(), "10sin(t)".into(), "2t".into()];
        app.form.eq_t = ["0".into(), "2pi".into()];
        app.form.eq_origin = true;
        app.handle_pick(Some(o), Some(Proj::H));
        let e = app.scene.objects.last().unwrap();
        assert!(matches!(e.def, Def::CurveEq { origin: Some(x), .. } if x == o), "{:?}", app.form.message);
        let e = e.id;
        let first = |app: &DgApp| app.scene.evaluate()[&e].as_path().unwrap().0[0];
        assert!((first(&app) - V3::new(20.0, 20.0, 30.0)).len() < 1e-9);
        if let Def::Point { p } = &mut app.scene.get_mut(o).unwrap().def {
            p.x = 0.0;
        }
        assert!((first(&app) - V3::new(10.0, 20.0, 30.0)).len() < 1e-9);
        // удаление точки удаляет и кривую
        app.scene.remove_cascade(o);
        assert!(app.scene.get(e).is_none());
    }

    /// Несколько объектов вращаются вместе: параллелограмм ABCD из четырёх отрезков
    /// вокруг внешней точки O — общие вершины поворачиваются один раз, фигура остаётся
    /// параллелограммом; ограничение на одну сторону поворачивает всю фигуру.
    #[test]
    fn rotate_parallelogram_together() {
        let mut s = Scene::default();
        let pa = V3::new(20.0, 10.0, 30.0);
        let pb = V3::new(60.0, 15.0, 40.0);
        let pc = V3::new(80.0, 40.0, 25.0);
        let pd = pa + pc - pb;
        let o = s.add("O".into(), Def::Point { p: V3::new(5.0, 5.0, 5.0) });
        let v: Vec<Id> = [("A", pa), ("B", pb), ("C", pc), ("D", pd)]
            .iter()
            .map(|(n, p)| s.add(n.to_string(), Def::Point { p: *p }))
            .collect();
        let sides: Vec<Id> = (0..4)
            .map(|i| {
                let (a, b) = (v[i], v[(i + 1) % 4]);
                let n = format!("{}{}", o_name(&s, a), o_name(&s, b));
                s.add(n, Def::Segment { a, b })
            })
            .collect();
        let before = s.evaluate();
        let n0 = s.objects.len();
        let mut app = DgApp { scene: s, ..Default::default() };
        app.set_tool(Tool::Rotate);
        app.handle_pick(Some(o), Some(Proj::H));
        for sd in &sides {
            app.handle_pick(Some(*sd), Some(Proj::H));
        }
        // повторный щелчок убирает объект, ещё один — возвращает
        app.handle_pick(Some(sides[2]), Some(Proj::H));
        assert_eq!(app.form.slots.len(), 4);
        app.handle_pick(Some(sides[2]), Some(Proj::H));
        assert_eq!(app.form.slots.len(), 5, "{:?}", app.form.message);
        assert_eq!(app.rot_preview(&before).len(), 4, "по дуге на каждую вершину");
        app.form.rot_angle = 40.0;
        app.create_object();
        // 4 новые точки + 4 стороны
        assert_eq!(app.scene.objects.len(), n0 + 8, "{:?}", app.form.message);
        assert_eq!(app.sel.len(), 4);
        let g = app.scene.evaluate();
        let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
        for (sn, a, b) in [("A₁B₁", "A₁", "B₁"), ("B₁C₁", "B₁", "C₁"), ("C₁D₁", "C₁", "D₁"), ("D₁A₁", "D₁", "A₁")] {
            let Def::Segment { a: sa, b: sb } = app.scene.get(id(&app, sn)).unwrap().def else { panic!("{sn}") };
            assert_eq!((sa, sb), (id(&app, a), id(&app, b)), "{sn} соединяет общие повёрнутые вершины");
        }
        // форма сохранена: длины сторон, параллелограмм, высоты z не меняются (ось ⊥ π₁)
        for (x, y) in [("A", "B"), ("B", "C"), ("C", "D"), ("D", "A")] {
            let (x1, y1) = (format!("{x}₁"), format!("{y}₁"));
            assert!(((p(&x1) - p(&y1)).len() - (p(x) - p(y)).len()).abs() < 1e-9);
            assert!((p(&x1).z - p(x).z).abs() < 1e-9);
        }
        assert!((p("A₁") + p("C₁") - p("B₁") - p("D₁")).len() < 1e-9);
        // одна сторона ∥ x в π₁ — поворачивается вся фигура одним углом
        app.set_tool(Tool::Horizontal);
        app.handle_pick(Some(id(&app, "A₁B₁")), Some(Proj::H));
        constraints::solve(&mut app.scene, &[]);
        let g = app.scene.evaluate();
        let p = |n: &str| g[&id(&app, n)].as_point().unwrap();
        assert!((p("A₁").y - p("B₁").y).abs() < 1e-6, "A′₁B′₁ ∥ x");
        assert!((p("C₁").y - p("D₁").y).abs() < 1e-6, "C′₁D′₁ тоже ∥ x");
        assert!((p("A₁") + p("C₁") - p("B₁") - p("D₁")).len() < 1e-6, "по-прежнему параллелограмм");
        let angles: Vec<f64> = app
            .scene
            .objects
            .iter()
            .filter_map(|o| match o.def {
                Def::PointRot { angle, .. } => Some(angle),
                _ => None,
            })
            .collect();
        assert_eq!(angles.len(), 4);
        assert!(angles.iter().all(|a| (a - angles[0]).abs() < 1e-9) && (angles[0] - 40.0).abs() > 1.0, "{angles:?}");
        for n in ["O", "A", "B", "C", "D"] {
            let i = id(&app, n);
            assert!((g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len() < 1e-6, "{n} сдвинулась");
        }
    }

    /// Треугольник ABC (три стороны и плоскость ABC) вокруг своей вершины A:
    /// A остаётся, B и C поворачиваются по одному разу, все объекты на общих вершинах.
    #[test]
    fn rotate_triangle_together() {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(70.0, 20.0, 10.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 50.0, 45.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(15.0, 15.0, 30.0) });
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let bc = s.add("BC".into(), Def::Segment { a: b, b: c });
        let ca = s.add("CA".into(), Def::Segment { a: c, b: a });
        let abc = s.add("ABC".into(), Def::Plane3P { a, b, c });
        let n0 = s.objects.len();
        let before = s.evaluate();
        let mut app = DgApp { scene: s, ..Default::default() };
        app.set_tool(Tool::Rotate);
        app.set_cur_plane(PlaneRef::Main(Proj::V)); // ось ⊥ π₂
        app.handle_pick(Some(a), Some(Proj::V));
        for o in [ab, bc, ca, abc] {
            app.handle_pick(Some(o), Some(Proj::V));
        }
        app.handle_pick(Some(a), Some(Proj::V)); // центр не становится объектом
        assert_eq!(app.form.slots, vec![a, ab, bc, ca, abc]);
        app.form.rot_angle = -65.0;
        app.create_object();
        assert_eq!(app.scene.objects.len(), n0 + 2 + 4, "B₁, C₁ и четыре объекта: {:?}", app.form.message);
        assert!(!app.scene.objects.iter().any(|o| o.name == "A₁"), "центр не поворачивается");
        let (b1, c1) = (id(&app, "B₁"), id(&app, "C₁"));
        let def = |n: &str| app.scene.get(id(&app, n)).unwrap().def.clone();
        assert!(matches!(def("AB₁"), Def::Segment { a: x, b: y } if x == a && y == b1));
        assert!(matches!(def("B₁C₁"), Def::Segment { a: x, b: y } if x == b1 && y == c1));
        assert!(matches!(def("C₁A"), Def::Segment { a: x, b: y } if x == c1 && y == a));
        assert!(matches!(def("AB₁C₁"), Def::Plane3P { a: x, b: y, c: z } if x == a && y == b1 && z == c1));
        let g = app.scene.evaluate();
        let p = |i: Id| g[&i].as_point().unwrap();
        // треугольник конгруэнтен, y (удаление от π₂) не изменились
        let side = |x: Id, y: Id| (p(x) - p(y)).len();
        assert!((side(a, b1) - side(a, b)).abs() < 1e-9);
        assert!((side(b1, c1) - side(b, c)).abs() < 1e-9);
        assert!((side(c1, a) - side(c, a)).abs() < 1e-9);
        assert!((p(b1).y - p(b).y).abs() < 1e-9 && (p(c1).y - p(c).y).abs() < 1e-9);
        // фронтальная проекция повёрнута на один угол для обеих вершин
        let ang = |x: V3| (x.z - p(a).z).atan2(x.x - p(a).x);
        let d1 = ang(p(b1)) - ang(p(b));
        let d2 = ang(p(c1)) - ang(p(c));
        let w = |d: f64| (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        assert!((w(d1 - d2)).abs() < 1e-9 && w(d1).abs() > 0.5);
        assert!(g.contains_key(&id(&app, "AB₁C₁")));
        let _ = before;
    }

    /// Угол поворота подбирается решателем по ограничениям ∥ / ⊥ / ∥ оси на повёрнутый
    /// отрезок; исходные точки остаются на месте.
    #[test]
    fn rotation_angle_by_constraints() {
        let setup = || {
            let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
            let (a, ab) = (id(&app, "A"), id(&app, "AB"));
            app.set_tool(Tool::Rotate);
            app.handle_pick(Some(a), Some(Proj::H));
            app.handle_pick(Some(ab), Some(Proj::H));
            app.form.rot_angle = 10.0;
            app.create_object();
            app
        };
        let dir_h = |app: &DgApp, n: &str| {
            let g = app.scene.evaluate();
            let l = g[&id(app, n)].as_line().unwrap();
            let (u, v) = Proj::H.uv(l.d);
            let k = u.hypot(v);
            (u / k, v / k)
        };
        let angle = |app: &DgApp| match app.scene.get(id(app, "B₁")).unwrap().def {
            Def::PointRot { angle, .. } => angle,
            _ => panic!(),
        };
        let before = Scene::demo_aux().evaluate();
        let still = |app: &DgApp| {
            let g = app.scene.evaluate();
            for n in ["A", "B"] {
                let i = id(app, n);
                assert!((g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len() < 1e-6, "{n} сдвинулась");
            }
        };
        // ∥ оси x (горизонтальность в π₁)
        let mut app = setup();
        let ab1 = id(&app, "AB₁");
        app.set_tool(Tool::Horizontal);
        app.handle_pick(Some(ab1), Some(Proj::H));
        constraints::solve(&mut app.scene, &[]);
        assert!(dir_h(&app, "AB₁").1.abs() < 1e-6, "{:?} {:?}", dir_h(&app, "AB₁"), app.form.message);
        assert!((angle(&app) - 10.0).abs() > 1.0);
        still(&app);
        // ⊥ исходному отрезку в π₁: поворот на ±90°
        let mut app = setup();
        let (ab, ab1) = (id(&app, "AB"), id(&app, "AB₁"));
        app.set_tool(Tool::Perp);
        app.handle_pick(Some(ab1), Some(Proj::H));
        app.handle_pick(Some(ab), Some(Proj::H));
        constraints::solve(&mut app.scene, &[]);
        let (d0, d1) = (dir_h(&app, "AB"), dir_h(&app, "AB₁"));
        assert!((d0.0 * d1.0 + d0.1 * d1.1).abs() < 1e-6, "{:?}", app.form.message);
        assert!((angle(&app).abs() - 90.0).abs() < 1e-3, "{}", angle(&app));
        still(&app);
        // ∥ исходному: угол 0 (или 180)
        let mut app = setup();
        let (ab, ab1) = (id(&app, "AB"), id(&app, "AB₁"));
        app.set_tool(Tool::Parallel);
        app.handle_pick(Some(ab1), Some(Proj::H));
        app.handle_pick(Some(ab), Some(Proj::H));
        constraints::solve(&mut app.scene, &[]);
        let a = angle(&app).rem_euclid(180.0);
        assert!(!(1e-3..=180.0 - 1e-3).contains(&a), "{}", angle(&app));
        still(&app);
    }

    /// Меню замены плоскостей: оси всех пар смежных плоскостей, выбор делает плоскость текущей.
    #[test]
    fn plane_menu_axes() {
        let mut app = DgApp { scene: Scene::demo_aux(), ..Default::default() };
        let geo = app.scene.evaluate();
        let axes = app.all_axes(&geo);
        assert_eq!(axes.len(), 3); // x₁₂, x₁₄, x₄₅
        let p4 = app.scene.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
        assert_eq!(axes[1], (PlaneRef::Main(Proj::H), PlaneRef::Aux(p4)));
        app.open_plane_menu(&geo);
        assert_eq!(app.plane_menu, Some((0, 0)));
        app.apply_plane_menu(axes[2], 0);
        assert_eq!(app.cur_plane(), PlaneRef::Aux(p4));
        assert_eq!(app.form.pt_axis, Some(axes[2]));
        assert!(app.plane_menu.is_none());
        app.open_plane_menu(&geo);
        assert_eq!(app.plane_menu, Some((2, 0)));
        let ov = app.overlay(&geo, &work_box(&geo));
        assert_eq!(ov.hl_planes.len(), 2);
        assert!(ov.hl_planes[0].1 && !ov.hl_planes[1].1);
    }

    /// ∥ / ⊥ по прямой и двум точкам — щелчками в разном порядке и через предвыбор.
    #[test]
    fn dir_pts_via_clicks() {
        for perp in [false, true] {
            let tool = if perp { Tool::Perp } else { Tool::Parallel };
            for order in [[0usize, 1, 2], [1, 2, 0], [1, 0, 2]] {
                for pre in [false, true] {
                    let mut app = DgApp { scene: Scene::demo_constraints(), ..Default::default() };
                    app.scene.constraints.clear();
                    let objs = [id(&app, "KE"), id(&app, "A"), id(&app, "C")];
                    if pre {
                        app.set_tool(Tool::Select);
                        for i in order {
                            app.handle_pick(Some(objs[i]), Some(Proj::H));
                        }
                        app.tool_clicked(tool);
                    } else {
                        app.set_tool(tool);
                        for i in order {
                            app.handle_pick(Some(objs[i]), Some(Proj::H));
                        }
                    }
                    let msg = app.form.message.clone();
                    let c = app.scene.constraints.iter().find(|c| matches!(c.kind, CKind::DirPts { .. })).cloned();
                    assert!(c.is_some(), "perp={perp} order={order:?} pre={pre}: {msg:?}");
                    constraints::solve(&mut app.scene, &[]);
                    let g = app.scene.evaluate();
                    let e = constraints::error(&c.unwrap(), &g).unwrap();
                    assert!(e <= constraints::SATISFIED, "perp={perp} order={order:?}: невязка {e}");
                    // точки A и C остаются на месте — поворачивается прямая
                    let before = Scene::demo_constraints().evaluate();
                    for n in ["A", "C"] {
                        let i = id(&app, n);
                        let d = (g[&i].as_point().unwrap() - before[&i].as_point().unwrap()).len();
                        assert!(d < 1.0, "{n} сдвинулась на {d}");
                    }
                }
            }
        }
    }
}
