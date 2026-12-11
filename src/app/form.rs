//! Инструменты, режимы и состояние формы построения (диалога).

use super::*;

// ---------------------------------------------------------------------------
// Инструменты

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(super) enum Tool {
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
    /// Прямая через точку: перпендикуляр к плоскости / прямой, параллельная прямой.
    Through,
    /// Главные линии плоскости и линии наибольшего наклона.
    PlaneLines,
    /// Касательная плоскость и нормаль к поверхности.
    Tangent,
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
    /// Плоскопараллельное перемещение.
    Move,
    Align,
    TrueLen,
    EpLine,
    /// Размеры и надписи (ГОСТ 2.307, 2.316).
    Annot,
    MeasDist,
    MeasAngle,
    MeasPointPlane,
    MeasLinePlane,
    MeasPlanes,
}

/// Элемент компактной панели: отдельный инструмент или группа с выпадающим списком.
pub(super) enum BarItem {
    One(Tool),
    Many(&'static str, &'static [Tool]),
}

/// Компактная панель: частые инструменты — кнопками, остальные собраны в группы.
pub(super) const BAR: &[&[BarItem]] = {
    use BarItem::*;
    use Tool::*;
    &[
        &[One(Select)],
        &[One(Point), One(Segment), One(Line), One(Plane3), One(Plane)],
        &[
            Many("Кривые", &[Circle, Arc, Spline, Bezier, CurveEq]),
            Many("Поверхности", &[Ruled, NonRuled, Loft, Sweep]),
            Many("Многогранники", &[Prism, Pyramid]),
        ],
        &[
            Many("Пересечения", &[PointLL, PointLP, LinePP]),
            Many("Перпендикуляр, параллельная, линии плоскости", &[Through, PlaneLines]),
            Many("Поверхности: точки, линии, сечения", &[PointSurf, LineSurf, SurfPlane, SurfSurf, Tangent]),
        ],
        &[
            Many("Способы преобразования чертежа", &[AuxPlane, Rotate, Move, Align]),
            Many("Натуральная величина, развёртки, линии построения, размеры и надписи", &[TrueLen, Unfold, EpLine, Annot]),
        ],
        &[One(Dimension), Many("Ограничения", &[Coincident, Parallel, Perp, Horizontal, Vertical, Equal, Fix])],
        &[Many("Измерения в 3D", &[MeasDist, MeasAngle, MeasPointPlane, MeasLinePlane, MeasPlanes])],
    ]
};

impl Tool {
    /// Группы панели инструментов (разделяются чертой, как в Onshape).
    pub(super) const GROUPS: [&'static [Tool]; 11] = [
        &[Tool::Select],
        &[Tool::Point, Tool::Segment, Tool::Line, Tool::Plane3, Tool::Plane],
        &[Tool::Circle, Tool::Arc, Tool::Spline, Tool::Bezier, Tool::CurveEq],
        &[Tool::Ruled, Tool::NonRuled, Tool::Loft, Tool::Sweep, Tool::Prism, Tool::Pyramid],
        &[Tool::PointLL, Tool::PointLP, Tool::LinePP],
        &[Tool::Through, Tool::PlaneLines],
        &[Tool::PointSurf, Tool::LineSurf, Tool::SurfPlane, Tool::SurfSurf, Tool::Tangent],
        &[Tool::AuxPlane, Tool::Rotate, Tool::Move, Tool::Align],
        &[Tool::TrueLen, Tool::EpLine, Tool::Annot, Tool::Unfold],
        &[Tool::Dimension, Tool::Coincident, Tool::Parallel, Tool::Horizontal, Tool::Vertical, Tool::Perp, Tool::Equal, Tool::Fix],
        &[Tool::MeasDist, Tool::MeasAngle, Tool::MeasPointPlane, Tool::MeasLinePlane, Tool::MeasPlanes],
    ];

    pub(super) fn icon(self) -> Icon {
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
            Tool::Through => Icon::PerpLine,
            Tool::PlaneLines => Icon::PlaneLines,
            Tool::Tangent => Icon::Tangent,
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
            Tool::Move => Icon::Move,
            Tool::Align => Icon::Align,
            Tool::TrueLen => Icon::TrueLen,
            Tool::EpLine => Icon::EpLine,
            Tool::Annot => Icon::Annot,
            Tool::MeasDist => Icon::MeasDist,
            Tool::MeasAngle => Icon::MeasAngle,
            Tool::MeasPointPlane => Icon::MeasPointPlane,
            Tool::MeasLinePlane => Icon::MeasLinePlane,
            Tool::MeasPlanes => Icon::MeasPlanes,
        }
    }

    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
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
            Tool::Through => "Перпендикуляр / параллельная",
            Tool::PlaneLines => "Линии плоскости: h, f, p, линия ската",
            Tool::Tangent => "Касательная плоскость, нормаль",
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
            Tool::Move => "Плоскопараллельное перемещение",
            Tool::Align => "Совмещение",
            Tool::TrueLen => "Прямоугольный треугольник",
            Tool::EpLine => "Линия построения",
            Tool::Annot => "Размер, надпись (ГОСТ)",
            t => match t.measure() {
                Some(k) => k.title(),
                None => "",
            },
        })
    }

    pub(super) fn tip(self) -> &'static str {
        match self {
            Tool::Select => "Выбор и перемещение (Esc). Проекции точек на эпюре можно перетаскивать.",
            Tool::Point => {
                "Точка: по координатам или двумя щелчками на эпюре (π₂, затем π₁ на линии связи). \
                            Щелчок по проекции прямой — точка на прямой."
            }
            Tool::Segment => "Отрезок по двум точкам",
            Tool::Line => "Прямая через две точки",
            Tool::Plane => "Плоскость: через прямую, уровня, проецирующая, ⊥ прямой, ∥ плоскости…",
            Tool::Plane3 => "Плоскость по трём точкам: щёлкните три точки",
            Tool::Circle => {
                "Окружность: уровня (центр, радиус), через три точки или по центру, точке \
                             на окружности и точке её плоскости"
            }
            Tool::Arc => {
                "Дуга окружности: через три точки или по центру, начальной точке и \
                          направлению на конец"
            }
            Tool::Loft => {
                "Поверхность по сечениям: щёлкайте линии-сечения по порядку (отрезки, кривые, \
                           окружности); ✔ или Enter — готово"
            }
            Tool::Sweep => {
                "Кинематическая поверхность: сечение (образующая) движется вдоль одной или \
                            нескольких направляющих; ✔ или Enter — готово"
            }
            Tool::Prism => {
                "Призма: щёлкайте вершины основания по порядку, щелчок по первой — замкнуть \
                            основание; затем вершину верхнего основания над первой точкой (боковое ребро)"
            }
            Tool::Pyramid => {
                "Пирамида: щёлкайте вершины основания по порядку, щелчок по первой — замкнуть \
                              основание; затем вершину пирамиды"
            }
            Tool::Unfold => {
                "Развёртка призмы, пирамиды, цилиндра или конуса: щёлкните тело. Линии сечений и \
                             точки на теле переносятся на развёртку"
            }
            Tool::Spline => {
                "Кривая через точки: щёлкайте точки по порядку; ✔ или Enter — готово, \
                             щелчок по первой точке — замкнуть"
            }
            Tool::Bezier => {
                "Кривая Безье по опорным точкам: щёлкайте точки по порядку (первая и последняя лежат \
                             на кривой, остальные её «притягивают»); ✔ или Enter — готово"
            }
            Tool::CurveEq => {
                "Параметрическая кривая x(t), y(t), z(t): винтовая линия, спираль, эллипс… \
                              Можно отсчитывать координаты от точки"
            }
            Tool::Ruled => {
                "Линейчатая поверхность: цилиндрическая, коническая, с двумя направляющими \
                            (цилиндроид, косая плоскость); ограничивается направляющими или плоскостью"
            }
            Tool::NonRuled => "Поверхность вращения (ось + образующая), сфера, тор",
            Tool::PointLL => "Точка пересечения двух прямых",
            Tool::PointLP => "Точка пересечения прямой и плоскости",
            Tool::LinePP => "Линия пересечения двух плоскостей",
            Tool::SurfPlane => {
                "Сечение поверхности плоскостью: щёлкните поверхность, затем секущую плоскость. \
                                Натуральную величину сечения можно построить в свойствах (совмещением)"
            }
            Tool::LineSurf => {
                "Точки входа и выхода прямой: щёлкните прямую (отрезок), затем поверхность. \
                               Для выбранной точки показано решение через вспомогательную проецирующую плоскость"
            }
            Tool::SurfSurf => {
                "Линия пересечения двух поверхностей: щёлкните обе. Построение показано способом \
                               посредников (подбирается по поверхностям); способ и шаги — в свойствах линии"
            }
            Tool::PointSurf => {
                "Точка на поверхности по одной проекции: щёлкните поверхность, затем место \
                                в любом поле — недостающая проекция строится по параллели (сечению уровня). \
                                Точки ставятся цепочкой, Esc — завершить"
            }
            Tool::Through => {
                "Прямая через точку: перпендикуляр к плоскости или прямой (с основанием — \
                              расстояние от точки), нормаль к плоскости, прямая ∥ прямой. Щёлкните точку, \
                              затем плоскость или прямую"
            }
            Tool::PlaneLines => {
                "Главные линии плоскости через точку: горизонталь, фронталь, профильная прямая; \
                                 линия наибольшего наклона к π₁ или π₂ (угол плоскости с ней — в свойствах). \
                                 Щёлкните плоскость, затем точку"
            }
            Tool::Tangent => {
                "Касательная плоскость или нормаль к поверхности в её точке: щёлкните поверхность, \
                              затем точку на ней (например, построенную инструментом «Точка на поверхности»)"
            }
            Tool::Dimension => {
                "Размер в проекции: отрезок → длина проекции; две точки или точка и прямая → \
                                расстояние; две прямые → угол"
            }
            Tool::Coincident => "Совпадение проекций двух точек или принадлежность проекции точки проекции прямой",
            Tool::Parallel => "Параллельность проекций двух прямых или прямой и прямой через две точки; ось доп. плоскости ∥ прямой",
            Tool::Perp => "Перпендикулярность проекций двух прямых или прямой и прямой через две точки; ось доп. плоскости ⊥ прямой",
            Tool::Horizontal => "Проекция прямой (или двух точек) параллельна оси эпюра",
            Tool::Vertical => "Проекция прямой (или двух точек) по линии связи — перпендикулярна оси",
            Tool::Equal => "Равенство длин проекций двух отрезков",
            Tool::Fix => "Закрепить точку: решатель её не двигает",
            Tool::AuxPlane => {
                "Способ замены плоскостей проекций: новая плоскость π₄ (π₅…) ⊥ π₁ или π₂. \
                               Щёлкните две точки новой оси в поле π₁ или π₂ — на эпюре появятся \
                               новые проекции точек (Aᴵⱽ…), в 3D — сама плоскость"
            }
            Tool::TrueLen => {
                "Метод прямоугольного треугольника: щёлкните проекцию отрезка — на ней строится \
                              треугольник; гипотенуза — натуральная величина, угол — наклон к плоскости проекций"
            }
            Tool::Annot => {
                "Оформление чертежа: линейный размер по ГОСТ 2.307 (выносные линии, стрелки, размерное \
                            число), надпись и надпись с линией-выноской (ГОСТ 2.316). Попадают в PDF, SVG и DXF; \
                            размер и надпись можно перетаскивать"
            }
            Tool::EpLine => {
                "Линия построения — только на эпюре, в 3D не строится: два щелчка (по проекциям \
                             точек — линия следует за ними); цепочкой, Esc — завершить"
            }
            Tool::Align => {
                "Способ совмещения: плоскость поворачивается вокруг своего следа (или линии уровня) \
                            до совмещения с плоскостью проекций — фигура в ней видна в натуральную величину; \
                            есть и обратный поворот"
            }
            Tool::Move => {
                "Плоскопараллельное перемещение: фигура движется параллельно плоскости проекций — \
                           её проекция на эту плоскость сохраняет форму и размеры (поворот и сдвиг), на \
                           смежной плоскости точки движутся по прямым ∥ оси. Щёлкните опорную точку, затем \
                           объекты; угол и сдвиг — в диалоге, копию можно перетаскивать на эпюре"
            }
            Tool::Rotate => {
                "Способ вращения: поворот точки, отрезка, прямой или плоскости вокруг \
                             проецирующей оси, проходящей через точку (ось ⊥ выбранной плоскости). \
                             Щёлкните центр, затем объект; угол — в диалоге или «∥ оси»"
            }
            Tool::MeasDist => {
                "Натуральная длина отрезка, расстояние между двумя точками или от точки до прямой. \
                               Только для анализа: на эпюре не сохраняется"
            }
            Tool::MeasAngle => "Натуральный угол между двумя прямыми (в т.ч. скрещивающимися)",
            Tool::MeasPointPlane => "Расстояние от точки до плоскости",
            Tool::MeasLinePlane => "Угол прямой с плоскостью",
            Tool::MeasPlanes => "Угол между плоскостями (линейный угол двугранного угла)",
        }
    }

    pub(super) fn is_constraint(self) -> bool {
        matches!(
            self,
            Tool::Dimension | Tool::Coincident | Tool::Parallel | Tool::Horizontal | Tool::Vertical | Tool::Perp | Tool::Equal | Tool::Fix
        )
    }

    /// Инструмент анализа 3D.
    pub(super) fn measure(self) -> Option<MKind> {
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
    pub(super) fn dialogless(self) -> bool {
        self.is_constraint() || self.measure().is_some() || matches!(self, Tool::Segment | Tool::Line)
    }

    pub(super) fn result_kind(self) -> Kind {
        match self {
            Tool::Segment | Tool::Line | Tool::LinePP | Tool::PlaneLines => Kind::Linear,
            Tool::Through => Kind::Linear,
            Tool::Plane | Tool::Plane3 => Kind::Plane,
            Tool::Tangent => Kind::Plane,
            Tool::Circle | Tool::Arc | Tool::Spline | Tool::Bezier | Tool::CurveEq => Kind::Curve,
            Tool::Ruled | Tool::NonRuled | Tool::Loft | Tool::Sweep => Kind::Surface,
            Tool::AuxPlane => Kind::Aux,
            Tool::TrueLen | Tool::EpLine | Tool::Annot => Kind::Epure,
            _ => Kind::Point,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum PlaneMode {
    #[default]
    ThreePoints,
    PointLine,
    TwoLines,
    Level,
    Projecting,
    Perp,
    Parallel,
    Traces,
}

impl PlaneMode {
    pub(super) const ALL: [PlaneMode; 8] = [
        PlaneMode::ThreePoints,
        PlaneMode::PointLine,
        PlaneMode::TwoLines,
        PlaneMode::Level,
        PlaneMode::Projecting,
        PlaneMode::Perp,
        PlaneMode::Parallel,
        PlaneMode::Traces,
    ];
    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            PlaneMode::ThreePoints => "по трём точкам",
            PlaneMode::PointLine => "через точку и прямую",
            PlaneMode::TwoLines => "через две прямые",
            PlaneMode::Level => "плоскость уровня",
            PlaneMode::Projecting => "проецирующая через прямую",
            PlaneMode::Perp => "через точку ⊥ прямой",
            PlaneMode::Parallel => "через точку ∥ плоскости",
            PlaneMode::Traces => "следами (h₀, f₀, точка схода X)",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum CircleMode {
    #[default]
    Level,
    ThreePoints,
    CenterPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum ArcMode {
    #[default]
    ThreePoints,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum RuledMode {
    #[default]
    Cylinder,
    CylinderToPlane,
    Cone,
    TwoDirectrices,
}

impl RuledMode {
    pub(super) const ALL: [RuledMode; 4] = [RuledMode::Cylinder, RuledMode::CylinderToPlane, RuledMode::Cone, RuledMode::TwoDirectrices];
    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            RuledMode::Cylinder => "цилиндрическая (направляющая + образующая)",
            RuledMode::CylinderToPlane => "цилиндрическая до плоскости",
            RuledMode::Cone => "коническая (направляющая + вершина)",
            RuledMode::TwoDirectrices => "с двумя направляющими (цилиндроид, косая пл.)",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum SurfMode {
    #[default]
    Revolution,
    Sphere,
    SphereCP,
    Ellipsoid,
    Torus,
}

impl SurfMode {
    pub(super) const ALL: [SurfMode; 5] =
        [SurfMode::Revolution, SurfMode::Sphere, SurfMode::SphereCP, SurfMode::Ellipsoid, SurfMode::Torus];
    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            SurfMode::Revolution => "вращения (ось + образующая)",
            SurfMode::Sphere => "сфера / шар (центр, R)",
            SurfMode::SphereCP => "сфера (центр + точка на ней)",
            SurfMode::Ellipsoid => "эллипсоид (центр, полуоси)",
            SurfMode::Torus => "тор",
        })
    }
}

/// Режим инструмента «Перпендикуляр / параллельная».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum ThroughMode {
    /// Перпендикуляр из точки на плоскость: основание K и отрезок PK.
    #[default]
    PerpPlane,
    /// Перпендикуляр из точки на прямую: основание K и отрезок PK.
    PerpLine,
    /// Прямая через точку ⊥ плоскости (без основания).
    Normal,
    /// Прямая через точку ∥ прямой.
    Parallel,
}

impl ThroughMode {
    pub(super) const ALL: [ThroughMode; 4] = [ThroughMode::PerpPlane, ThroughMode::PerpLine, ThroughMode::Normal, ThroughMode::Parallel];
    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            ThroughMode::PerpPlane => "перпендикуляр к плоскости (с основанием)",
            ThroughMode::PerpLine => "перпендикуляр к прямой (с основанием)",
            ThroughMode::Normal => "прямая ⊥ плоскости",
            ThroughMode::Parallel => "прямая ∥ прямой",
        })
    }
}

pub(super) const P: &[Kind] = &[Kind::Point];
pub(super) const DIRX: &[Kind] = &[Kind::Linear, Kind::Curve];
pub(super) const LN: &[Kind] = &[Kind::Linear];
pub(super) const PL: &[Kind] = &[Kind::Plane, Kind::Aux];
pub(super) const ROT: &[Kind] = &[Kind::Point, Kind::Linear, Kind::Plane, Kind::Curve];
pub(super) const PLN: &[Kind] = &[Kind::Plane];
pub(super) const SRF: &[Kind] = &[Kind::Surface];

pub(super) type Slot = (&'static str, &'static [Kind]);

/// Результат обработки выбранных для ограничения объектов.
pub(super) enum Step {
    Wait,
    Done(CKind),
    Err(String),
}

/// Режим инструмента «Размер, надпись».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum AnnotMode {
    #[default]
    Dim,
    Note,
    Leader,
}

impl AnnotMode {
    pub(super) const ALL: [AnnotMode; 3] = [AnnotMode::Dim, AnnotMode::Note, AnnotMode::Leader];
    pub(super) fn title(self) -> &'static str {
        crate::i18n::tr(match self {
            AnnotMode::Dim => "размер",
            AnnotMode::Note => "надпись",
            AnnotMode::Leader => "надпись с выноской",
        })
    }
}

#[derive(Default)]
pub(super) struct Form {
    pub(super) tool: Tool,
    pub(super) plane_mode: PlaneMode,
    pub(super) circle_mode: CircleMode,
    pub(super) ruled_mode: RuledMode,
    pub(super) surf_mode: SurfMode,
    pub(super) radius: f64,
    pub(super) small: f64,
    pub(super) name: String,
    pub(super) xyz: [f64; 3],
    /// Выбранные объекты (для построений — по слотам, для ограничений — по порядку).
    pub(super) slots: Vec<Id>,
    /// Поля ввода открытого диалога по порядку (id, числовое ли) — для клавиатуры.
    pub(super) fields: Vec<(egui::Id, bool)>,
    /// Какой диалог открыт: при смене — фокус на первое поле.
    pub(super) dlg_key: Option<(Tool, Option<Id>, Option<Id>)>,
    /// Поставить фокус на первое поле в следующем кадре.
    pub(super) refocus: bool,
    /// Поле эпюра, в котором выбран каждый объект из `slots` (для ограничений).
    pub(super) slot_projs: Vec<Option<Proj>>,
    pub(super) axis: Option<Axis>,
    pub(super) level: f64,
    pub(super) proj: Option<ProjKind>,
    /// Поле эпюра для создаваемого ограничения.
    pub(super) cproj: Option<Proj>,
    /// Первая указанная на эпюре проекция строящейся точки.
    pub(super) pending: Option<(Proj, f64, f64)>,
    /// Последнее созданное размерное ограничение (его значение правится в диалоге).
    pub(super) last_dim: Option<Id>,
    pub(super) message: Option<(bool, String)>,
    /// Замкнуть строящуюся кривую.
    pub(super) spline_closed: bool,
    /// Первая точка новой оси дополнительной плоскости проекций (на эпюре)
    /// и поле, в котором она указана (для основной базовой плоскости).
    pub(super) aux_first: Option<(f64, f64)>,
    pub(super) aux_field: Option<Proj>,
    /// Текущая дополнительная плоскость (None — текущая основная `cur_main`).
    pub(super) aux_base: Option<Id>,
    /// Текущая основная плоскость, когда доп. не выбрана.
    pub(super) cur_main: Proj,
    /// Ось перехода, по которой строится точка двумя щелчками.
    pub(super) pt_axis: Option<(PlaneRef, PlaneRef)>,
    /// Первая проекция точки в паре с доп. плоскостью: (в поле второй плоскости?, точка эпюра).
    pub(super) pending_aux: Option<(bool, (f64, f64))>,
    /// Вращение: угол (°) и плоскость, ⊥ которой ось (None — текущая).
    pub(super) rot_angle: f64,
    /// Плоскопараллельное перемещение: сдвиг проекции на эпюре (вправо, вниз).
    pub(super) move_shift: (f64, f64),
    pub(super) rot_plane: Option<PlaneRef>,
    /// Кривая по уравнениям: x(t), y(t), z(t), границы t (формулы-константы, например 2pi)
    /// и отсчёт от точки.
    pub(super) eq: [String; 3],
    pub(super) eq_t: [String; 2],
    pub(super) eq_origin: bool,
    pub(super) arc_mode: ArcMode,
    /// Дуга по центру: большая дуга.
    pub(super) arc_big: bool,
    /// Полуоси эллипсоида вдоль x, y, z.
    pub(super) semi: [f64; 3],
    /// Совмещение: с какой плоскостью проекций, вокруг линии уровня (иначе — следа),
    /// в другую сторону, доля поворота, обратный поворот.
    pub(super) align_onto: Proj,
    pub(super) align_level: bool,
    pub(super) align_flip: bool,
    pub(super) align_frac: f64,
    pub(super) align_back: bool,
    /// Линия построения: первая точка, штриховая, продолжить в обе стороны.
    pub(super) ep_first: Option<EpPt>,
    pub(super) ep_dashed: bool,
    /// Размеры и надписи: режим, текст и уже указанные точки.
    pub(super) annot_mode: AnnotMode,
    pub(super) annot_text: String,
    pub(super) annot_pts: Vec<EpPt>,
    pub(super) ep_ext: bool,
    /// Точка на поверхности: дальняя от наблюдателя (невидимая).
    pub(super) surf_back: bool,
    /// Призма / пирамида: основание замкнуто, ждём вершину.
    pub(super) poly_closed: bool,
    pub(super) through_mode: ThroughMode,
    pub(super) plane_line: Option<PlaneLineKind>,
    /// Касательная: нормаль вместо плоскости.
    pub(super) tangent_normal: bool,
    /// Плоскость следами: x точки схода, углы h₀ и f₀ с осью x.
    pub(super) traces: [f64; 3],
}

/// Определение объекта, построенного только по точкам, с заменой точек (`None` — объект
/// не такой).
pub(super) fn remap_def(def: &Def, m: &dyn Fn(Id) -> Id) -> Option<Def> {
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
pub(super) const EQ_PRESETS: [(&str, [&str; 5]); 8] = [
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
pub(super) fn eval_const(s: &str) -> Result<f64, String> {
    let e = crate::expr::parse(s)?;
    let v = e.eval(0.0);
    if e.uses_t() || !v.is_finite() {
        return Err("граница t должна быть числом (можно pi, 2pi…)".into());
    }
    Ok(v)
}

/// Плоскость проекций: основная или дополнительная.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaneRef {
    Main(Proj),
    Aux(Id),
}

impl Default for PlaneRef {
    fn default() -> Self {
        PlaneRef::Main(Proj::H)
    }
}

impl Form {
    pub(super) fn set_eq_preset(&mut self, i: usize) {
        let f = EQ_PRESETS[i].1;
        self.eq = [f[0], f[1], f[2]].map(String::from);
        self.eq_t = [f[3], f[4]].map(String::from);
    }

    pub(super) fn slot_spec(&self) -> Vec<Slot> {
        match self.tool {
            Tool::PointLL => vec![("Прямая 1", LN), ("Прямая 2", LN)],
            Tool::PointLP => vec![("Прямая", LN), ("Плоскость", PL)],
            Tool::Segment | Tool::Line => vec![("Точка 1", P), ("Точка 2", P)],
            Tool::LinePP => vec![("Плоскость 1", PL), ("Плоскость 2", PL)],
            Tool::SurfPlane => vec![("Поверхность", SRF), ("Секущая плоскость", PL)],
            Tool::LineSurf => vec![("Прямая", LN), ("Поверхность", SRF)],
            Tool::SurfSurf => vec![("Поверхность 1", SRF), ("Поверхность 2", SRF)],
            Tool::PointSurf => vec![("Поверхность", SRF)],
            Tool::Through => match self.through_mode {
                ThroughMode::PerpPlane | ThroughMode::Normal => vec![("Точка", P), ("Плоскость", PL)],
                ThroughMode::PerpLine | ThroughMode::Parallel => vec![("Точка", P), ("Прямая", LN)],
            },
            Tool::PlaneLines => vec![("Плоскость", PL), ("Точка", P)],
            Tool::Tangent => vec![("Поверхность", SRF), ("Точка на поверхности", P)],
            Tool::Rotate => vec![("Центр (ось через точку)", P), ("Объект", ROT)],
            Tool::Move => vec![("Опорная точка", P), ("Объект", ROT)],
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
                RuledMode::CylinderToPlane => {
                    vec![("Направляющая", DIRX), ("Направление образующих", LN), ("Ограничивающая плоскость", PL)]
                }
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
                PlaneMode::Traces => vec![],
            },
            _ => vec![],
        }
    }

    pub(super) fn reset_input(&mut self) {
        self.slots.clear();
        self.slot_projs.clear();
        self.pending = None;
        self.cproj = None;
        self.aux_first = None;
        self.pending_aux = None;
        self.ep_first = None;
        self.annot_pts.clear();
        self.poly_closed = false;
    }

    pub(super) fn busy(&self) -> bool {
        !self.slots.is_empty()
            || self.pending.is_some()
            || self.aux_first.is_some()
            || self.pending_aux.is_some()
            || self.ep_first.is_some()
            || !self.annot_pts.is_empty()
    }

    pub(super) fn build_object(&self) -> Result<Def, String> {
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
            Tool::SurfSurf => Def::SurfInter {
                a: ids[0],
                b: ids[1],
                method: crate::scene::InterMethod::Auto,
                meds: crate::scene::default_meds(),
                step: 0,
            },
            Tool::Plane3 => Def::Plane3P { a: ids[0], b: ids[1], c: ids[2] },
            Tool::Circle => match self.circle_mode {
                CircleMode::Level => Def::Circle { c: ids[0], axis: self.axis.unwrap_or(Axis::Z), r: self.radius },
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
                RuledMode::CylinderToPlane => Def::SurfCyl { dir: ids[0], genr: ids[1], bound: Some(ids[2]) },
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
                SurfMode::Torus => Def::Torus { c: ids[0], axis: self.axis.unwrap_or(Axis::Z), big: self.radius, small: self.small },
            },
            Tool::Plane => match self.plane_mode {
                PlaneMode::ThreePoints => Def::Plane3P { a: ids[0], b: ids[1], c: ids[2] },
                PlaneMode::PointLine => Def::PlanePL { p: ids[0], line: ids[1] },
                PlaneMode::TwoLines => Def::PlaneLL { a: ids[0], b: ids[1] },
                PlaneMode::Level => Def::PlaneLevel { axis: self.axis.unwrap_or(Axis::Z), value: self.level },
                PlaneMode::Projecting => Def::PlaneProj { kind: self.proj.unwrap_or(ProjKind::Horizontal), line: ids[0] },
                PlaneMode::Perp => Def::PlanePerp { p: ids[0], line: ids[1] },
                PlaneMode::Parallel => Def::PlanePar { p: ids[0], plane: ids[1] },
                PlaneMode::Traces => {
                    let [x, ah, af] = self.traces;
                    Def::PlaneTraces { x, ah, af }
                }
            },
            Tool::Through => match self.through_mode {
                // с основанием: отрезок до основания строится в create_object
                ThroughMode::PerpPlane | ThroughMode::PerpLine => Def::PointFoot { p: ids[0], to: ids[1] },
                ThroughMode::Normal => Def::LinePerp { p: ids[0], to: ids[1] },
                ThroughMode::Parallel => Def::LinePar { p: ids[0], line: ids[1] },
            },
            Tool::PlaneLines => Def::PlaneLine { plane: ids[0], p: ids[1], kind: self.plane_line.unwrap_or(PlaneLineKind::H) },
            Tool::Tangent if self.tangent_normal => Def::LineNormal { surf: ids[0], p: ids[1] },
            Tool::Tangent => Def::PlaneTangent { surf: ids[0], p: ids[1] },
            _ => return Err("Это не построение".into()),
        })
    }

    /// Разбор выбранных объектов для инструмента-ограничения.
    /// `finish` — пользователь подтвердил выбор (✓ или щелчок по пустому месту).
    pub(super) fn constraint_step(&self, scene: &Scene, finish: bool) -> Step {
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
                [Point, Point] | [Point, Linear] => Step::Done(CKind::Distance { a: id(0), b: id(1), value: 0.0 }),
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
                    [Linear, Linear] => {
                        Step::Done(if perp { CKind::Perp { a: id(0), b: id(1) } } else { CKind::Parallel { a: id(0), b: id(1) } })
                    }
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
                    if self.tool == Tool::Horizontal { CKind::Horizontal { a, b } } else { CKind::Vertical { a, b } }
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
    pub(super) fn hint(&self) -> String {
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
            Tool::Plane if self.plane_mode == PlaneMode::Traces => {
                "Задайте точку схода следов X на оси x и углы следов h₀ и f₀ с осью x, затем ✓ / Enter.".into()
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
            Tool::Annot => match (self.annot_mode, self.annot_pts.len()) {
                (AnnotMode::Dim, 0) => "Размер: щёлкните первую точку — проекцию точки (размер будет следовать за ней) или место эпюра.".into(),
                (AnnotMode::Dim, 1) => "Щёлкните вторую точку размера.".into(),
                (AnnotMode::Dim, _) => "Щёлкните, где пройдёт размерная линия (не ближе 10 мм к контуру). Esc — отмена.".into(),
                (AnnotMode::Note, _) => "Щёлкните, где начинается надпись (текст — в диалоге).".into(),
                (AnnotMode::Leader, 0) => "Выноска: щёлкните точку, к которой она идёт (проекцию точки или место на линии).".into(),
                (AnnotMode::Leader, _) => "Щёлкните, где разместить надпись на полке выноски.".into(),
            },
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
            Tool::Move if self.slots.len() >= 2 => {
                "Щёлкните ещё объекты (переместятся вместе) или задайте поворот и сдвиг, затем ✔ / Enter. Копию потом можно перетаскивать на эпюре.".into()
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

/// Инструменты на панели во время задания — по темам банка задач (`tasks::TOPICS`):
/// только то, что нужно для заданий темы (остальное — кнопкой «Все инструменты»).
pub(super) const TOPIC_TOOLS: [&[Tool]; 6] = {
    use Tool::*;
    [
        // точка и прямая
        &[Point, Segment, Line, EpLine, Plane, PointLP, TrueLen, AuxPlane],
        // плоскость
        &[Point, Segment, Line, EpLine, Plane3, Plane, PlaneLines, Through, PointLL, PointLP, LinePP],
        // взаимное положение
        &[Point, Segment, Line, EpLine, Plane3, Plane, Through, PointLL, PointLP, LinePP],
        // метрические задачи
        &[Point, Segment, Line, EpLine, Plane, PlaneLines, Through, PointLP, TrueLen, AuxPlane, Rotate],
        // поверхности и многогранники
        &[Point, Segment, Line, EpLine, Spline, Plane, PointSurf, LineSurf, SurfPlane, PointLP, AuxPlane, Align, TrueLen],
        // пересечение поверхностей и развёртки
        &[Point, Segment, EpLine, Spline, Plane, PointSurf, SurfPlane, SurfSurf, TrueLen, Unfold],
    ]
};
