//! Модель сцены: геометрические объекты, их определения и вычисление.
//!
//! Объекты хранятся в порядке создания; производный объект может ссылаться
//! только на уже существующие, поэтому вычисление идёт одним проходом.

use crate::constraints::{CKind, Constraint};
use crate::geom::Proj;
use crate::geom::*;
use crate::surfaces::{self as sf, SurfGeo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub type Id = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Способ построения линии пересечения поверхностей (способ посредников).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InterMethod {
    /// Построение не показывается (для выбранной линии — подсказка плоскостями уровня).
    #[default]
    None,
    /// Выбирается по поверхностям: плоскости уровня, если они рассекают обе
    /// поверхности по окружностям или прямым, иначе — сферы.
    Auto,
    /// Вспомогательные секущие плоскости, перпендикулярные оси: Z — горизонтальные
    /// плоскости уровня, Y — фронтальные, X — профильные.
    Planes(Axis),
    /// Вспомогательные концентрические сферы с центром в точке пересечения осей
    /// поверхностей вращения.
    Spheres,
    /// Эксцентрические сферы: тор и поверхность вращения с осью в плоскости
    /// симметрии тора; сфера проходит через окружность тора, центр — на оси.
    Eccentric,
    /// Частный случай: одна поверхность проецирующая — проекция линии на одно
    /// поле совпадает с её очерком, остальные — по принадлежности другой поверхности.
    Projecting,
    /// Пучок плоскостей через прямую, соединяющую вершины конусов (пирамид),
    /// или плоскости, параллельные образующим цилиндров (призм).
    Pencil,
    /// Многогранники: точки пересечения рёбер одного тела с другим.
    Edges,
}

pub fn default_meds() -> usize {
    5
}

/// Вид проецирующей плоскости.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjKind {
    /// Горизонтально-проецирующая (⊥ π1).
    Horizontal,
    /// Фронтально-проецирующая (⊥ π2).
    Frontal,
    /// Профильно-проецирующая (⊥ π3).
    Profile,
}

impl ProjKind {
    pub fn dir(self) -> V3 {
        match self {
            ProjKind::Horizontal => V3::Z,
            ProjKind::Frontal => V3::Y,
            ProjKind::Profile => V3::X,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            ProjKind::Horizontal => "горизонтально-проецирующая",
            ProjKind::Frontal => "фронтально-проецирующая",
            ProjKind::Profile => "профильно-проецирующая",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Def {
    /// Точка по координатам.
    Point { p: V3 },
    /// Точка пересечения двух прямых (отрезков).
    PointLL { a: Id, b: Id },
    /// Точка пересечения прямой и плоскости.
    PointLP { line: Id, plane: Id },
    /// Отрезок между двумя точками.
    Segment { a: Id, b: Id },
    /// Прямая через две точки.
    Line { a: Id, b: Id },
    /// Прямая пересечения двух плоскостей.
    LinePP { a: Id, b: Id },
    /// Плоскость по трём точкам.
    Plane3P { a: Id, b: Id, c: Id },
    /// Плоскость через точку и прямую.
    PlanePL { p: Id, line: Id },
    /// Плоскость через две пересекающиеся или параллельные прямые.
    PlaneLL { a: Id, b: Id },
    /// Плоскость уровня: координата `axis` = value.
    PlaneLevel { axis: Axis, value: f64 },
    /// Проецирующая плоскость через прямую.
    PlaneProj { kind: ProjKind, line: Id },
    /// Плоскость через точку перпендикулярно прямой.
    PlanePerp { p: Id, line: Id },
    /// Плоскость через точку параллельно другой плоскости.
    PlanePar { p: Id, plane: Id },
    /// Плоскость, заданная следами: точка схода следов X(`x`, 0, 0) на оси x и углы
    /// горизонтального следа h₀ и фронтального f₀ с осью x на эпюре (в градусах; угол
    /// отсчитывается от положительного направления оси x — на эпюре влево от O; h₀
    /// откладывается в поле π₁ вниз от оси, f₀ — в поле π₂ вверх).
    PlaneTraces { x: f64, ah: f64, af: f64 },
    /// Касательная плоскость к поверхности `surf` в её точке `p`.
    PlaneTangent { surf: Id, p: Id },

    // ----- прямые через точку и главные линии плоскости
    /// Основание перпендикуляра, опущенного из точки `p` на плоскость или прямую `to`.
    PointFoot { p: Id, to: Id },
    /// Прямая через точку `p`, перпендикулярная плоскости `to` или пересекающая
    /// прямую `to` под прямым углом.
    LinePerp { p: Id, to: Id },
    /// Прямая через точку `p`, параллельная прямой `line`.
    LinePar { p: Id, line: Id },
    /// Линия плоскости `plane` через точку `p` (если точка вне плоскости — через её
    /// проекцию на плоскость): горизонталь, фронталь, профильная прямая или линия
    /// наибольшего наклона (ската) к π₁ / π₂. В пределах фигуры плоскости (треугольника) — отрезок.
    PlaneLine { plane: Id, p: Id, kind: PlaneLineKind },
    /// Нормаль к поверхности `surf` в её точке `p`.
    LineNormal { surf: Id, p: Id },

    // ----- кривые
    /// Окружность уровня: центр, плоскость окружности ∥ плоскости проекций.
    Circle { c: Id, axis: Axis, r: f64 },
    /// Окружность через три точки.
    Circle3P { a: Id, b: Id, c: Id },
    /// Окружность: центр `c`, точка `a` на окружности, точка `b` задаёт плоскость (c, a, b).
    CircleCPP { c: Id, a: Id, b: Id },
    /// Дуга через три точки: от `a` через `b` к `c`.
    Arc3P { a: Id, b: Id, c: Id },
    /// Дуга окружности с центром `c` от точки `a` до луча c→`b` (радиус |ca|);
    /// `big` — большая дуга (дополнение до окружности).
    ArcC { c: Id, a: Id, b: Id, big: bool },
    /// Кривая (сплайн) через точки.
    Spline { pts: Vec<Id>, closed: bool },
    /// Кривая Безье по опорным (управляющим) точкам; степень = число точек − 1.
    /// Проходит через первую и последнюю точки, касается сторон опорной ломаной.
    Bezier { pts: Vec<Id> },
    /// Параметрическая кривая, заданная уравнениями x(t), y(t), z(t), t ∈ [t0, t1];
    /// если указано `origin` — координаты отсчитываются от этой точки.
    CurveEq { x: String, y: String, z: String, t0: f64, t1: f64, origin: Option<Id> },

    // ----- линейчатые поверхности
    /// Цилиндрическая: направляющая, образующая (отрезок задаёт направление и длину),
    /// необязательно — ограничивающая плоскость.
    SurfCyl { dir: Id, genr: Id, bound: Option<Id> },
    /// Коническая: направляющая и вершина.
    SurfCone { dir: Id, apex: Id },
    /// Линейчатая с двумя направляющими (цилиндроид, косая плоскость…),
    /// ограниченная этими направляющими.
    SurfRuled { a: Id, b: Id },

    // ----- поверхности вращения и нелинейчатые
    /// Поверхность вращения образующей вокруг оси.
    SurfRev { axis: Id, genr: Id },
    /// Сфера.
    Sphere { c: Id, r: f64 },
    /// Сфера с центром `c` через точку `p`.
    SphereCP { c: Id, p: Id },
    /// Эллипсоид: центр, полуоси вдоль x, y, z.
    Ellipsoid { c: Id, rx: f64, ry: f64, rz: f64 },
    /// Поверхность по сечениям: гладко проходит через линии `sects` по порядку.
    SurfLoft { sects: Vec<Id> },
    /// Кинематическая поверхность: сечение `sect` движется вдоль направляющих `guides`
    /// (с одной — параллельный перенос, с несколькими — сечение деформируется так,
    /// что его точки у начал направляющих скользят по ним).
    SurfSweep { sect: Id, guides: Vec<Id> },
    /// Тор: центр, ось ⊥ плоскости уровня, радиусы R (до центра образующей) и r.
    Torus { c: Id, axis: Axis, big: f64, small: f64 },

    // ----- дополнительные плоскости проекций (способ замены плоскостей)
    /// Дополнительная плоскость проекций π₄ (π₅…), перпендикулярная базовой:
    /// основной плоскости `base` (π₁, π₂, π₃) или, если задан `parent`, другой
    /// дополнительной плоскости (π₅ ⊥ π₄ и т. д.). Новая ось проекций задана двумя
    /// точками `p`, `q` в координатах поля базовой плоскости (для π₁ — (x, y),
    /// для π₂ — (x, z), для дополнительной — (вдоль её оси, высота)).
    /// `side` (±1) — по какую сторону от новой оси откладываются новые проекции.
    AuxProj {
        base: Proj,
        #[serde(default)]
        parent: Option<Id>,
        p: [f64; 2],
        q: [f64; 2],
        side: f64,
        /// Ограничение оси: ∥ или ⊥ проекции прямой на базовую плоскость
        /// (x₁₄ ∥ A′B′, x₄₅ ⊥ AᴵⱽBᴵⱽ). Ось проходит через `p`.
        #[serde(default)]
        align: Option<AuxAlign>,
    },

    // ----- способ вращения
    /// Точка `p`, повёрнутая вокруг проецирующей оси, которая проходит через точку `c`
    /// перпендикулярно плоскости проекций `plane`, на угол `angle` (в градусах,
    /// положительный — против часовой стрелки на эпюре).
    PointRot { p: Id, c: Id, plane: RotPlane, angle: f64 },
    /// Плоскопараллельное перемещение: точка `p`, повёрнутая вокруг проецирующей оси
    /// через опорную точку `c` (⊥ `plane`) на `angle` градусов и сдвинутая параллельно
    /// плоскости `plane` на `shift` — смещение её проекции на эпюре (вправо, вниз).
    /// Проекция фигуры на `plane` сохраняет форму и размеры, на смежной плоскости точки
    /// движутся по прямым ∥ оси.
    PointMove { p: Id, c: Id, plane: RotPlane, angle: f64, shift: (f64, f64) },
    /// Способ совмещения: точка `p` плоскости `plane`, повёрнутая вместе с плоскостью
    /// вокруг её следа на плоскости проекций `onto` (или, если задана точка `level`, —
    /// вокруг линии уровня через неё: горизонтали, фронтали, профильной прямой) до
    /// положения, параллельного `onto`. `flip` — поворот в другую сторону, `frac` — доля
    /// поворота (1 — совмещённое положение), `back` — обратный поворот (из совмещённого
    /// положения на плоскость).
    PointAlign { p: Id, plane: Id, onto: Proj, level: Option<Id>, flip: bool, frac: f64, back: bool },

    // ----- построения только на эпюре (в 3D не показываются)
    /// Метод прямоугольного треугольника: на проекции отрезка `seg` в поле `field` —
    /// катет-проекция, второй катет — разность расстояний концов до плоскости проекций,
    /// гипотенуза — натуральная величина, угол против второго катета — наклон к плоскости.
    TrueLen { seg: Id, field: RotPlane, flip: bool },
    /// Линия построения на эпюре: концы — места на чертеже или проекции точек;
    /// `ext` — продолжить в обе стороны (прямая).
    EpLine { a: EpPt, b: EpPt, dashed: bool, ext: bool },
    /// Линейный размер (ГОСТ 2.307) между точками эпюра `a`, `b`: размерная линия ∥ ab,
    /// отнесённая на `off` (единицы эпюра; знак — сторона), выносные линии, стрелки и
    /// размерное число над линией. `text` — своя надпись (пусто — измеренная длина).
    Dim { a: EpPt, b: EpPt, off: f64, text: String },
    /// Надпись на чертеже (левый конец строки — `at`); с выноской `leader` (ГОСТ 2.316) —
    /// линия-выноска от полки под надписью к точке чертежа, на конце — точка.
    Note { at: EpPt, text: String, leader: Option<EpPt> },
    /// Натуральная величина сечения `sect` — совмещением его плоскости с плоскостью проекций.
    SectionTrue {
        sect: Id,
        onto: Proj,
        /// Повернуть в другую сторону от оси совмещения.
        #[serde(default)]
        flip: bool,
    },

    // ----- позиционные задачи с поверхностями
    /// Сечение поверхности плоскостью.
    SurfSection { surf: Id, plane: Id },
    /// Линия пересечения двух поверхностей; `method` — способ посредников, которым
    /// показывается её построение, `meds` — число промежуточных посредников,
    /// `step` — сколько шагов построения показано (0 — все).
    SurfInter {
        a: Id,
        b: Id,
        #[serde(default)]
        method: InterMethod,
        #[serde(default = "default_meds")]
        meds: usize,
        #[serde(default)]
        step: usize,
    },
    /// Точка пересечения прямой с поверхностью: `index` — номер по ходу прямой (0 — вход).
    PointLS { line: Id, surf: Id, index: usize },
    /// Точка на поверхности по своей проекции на `proj` (координаты поля `uv`);
    /// `back` — дальняя от наблюдателя из точек с этой проекцией (невидимая).
    PointSurf { surf: Id, proj: Proj, uv: (f64, f64), back: bool },

    // ----- многогранники и развёртки
    /// Пирамида: основание (точки по контуру) и вершина.
    Pyramid { base: Vec<Id>, apex: Id },
    /// Призма: нижнее основание и вершина верхнего основания над первой точкой основания.
    Prism { base: Vec<Id>, top: Id },
    /// Развёртка тела (многогранник, цилиндр, конус); `at` — место на эпюре.
    Unfold { solid: Id, at: [f64; 2] },
}

/// Конец линии построения на эпюре.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EpPt {
    /// Место на чертеже (единицы длины от O, ось y вниз).
    Fixed([f64; 2]),
    /// Проекция точки на плоскость проекций. Для другого объекта — проекция его
    /// характерной точки (`Geo::anchor`): середины отрезка, центра треугольника
    /// плоскости, средней точки кривой, точки поверхности — так выноска (сноска)
    /// указывает на любой объект.
    On(Id, RotPlane),
}

impl EpPt {
    fn refs(self) -> Vec<Id> {
        match self {
            EpPt::Fixed(_) => vec![],
            EpPt::On(p, RotPlane::Main(_)) => vec![p],
            EpPt::On(p, RotPlane::Aux(a)) => vec![p, a],
        }
    }
    /// Положение на эпюре.
    pub fn resolve(self, g: &HashMap<Id, Geo>) -> Option<(f64, f64)> {
        match self {
            EpPt::Fixed(w) => Some((w[0], w[1])),
            EpPt::On(p, f) => Some(f.frame(g)?.epure_of(g.get(&p)?.anchor()?)),
        }
    }
}

/// Построение прямоугольного треугольника (в координатах эпюра).
#[derive(Clone, Copy, Debug)]
pub struct TrueLenTri {
    /// Проекции концов отрезка и вершина треугольника на перпендикуляре к проекции в `b`.
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub t: (f64, f64),
    /// Натуральная величина, разность расстояний до плоскости, угол наклона (°).
    pub len: f64,
    pub delta: f64,
    pub angle: f64,
}

/// Метод прямоугольного треугольника для отрезка AB в поле с рамкой `f`.
pub fn true_len_tri(f: &Frame, a: V3, b: V3, flip: bool) -> TrueLenTri {
    let (a2, b2) = (f.epure_of(a), f.epure_of(b));
    let delta = (b - a).dot(f.n);
    let (dx, dy) = (b2.0 - a2.0, b2.1 - a2.1);
    let pl = dx.hypot(dy);
    let dir = if pl > 1e-9 { (dx / pl, dy / pl) } else { (1.0, 0.0) };
    let s = if flip { -1.0 } else { 1.0 };
    let perp = (-dir.1 * s, dir.0 * s);
    let t = (b2.0 + perp.0 * delta.abs(), b2.1 + perp.1 * delta.abs());
    TrueLenTri { a: a2, b: b2, t, len: (b - a).len(), delta, angle: delta.abs().atan2(pl).to_degrees() }
}

/// Нормаль к плоскости проекций (координатная ось).
pub fn proj_normal(pr: Proj) -> V3 {
    match pr {
        Proj::H => V3::Z,
        Proj::V => V3::Y,
        Proj::W => V3::X,
    }
}

/// Ось и угол совмещения: плоскость `pl` поворачивается вокруг прямой её пересечения
/// с плоскостью уровня (нормаль к `onto`, координата `h`) до положения, параллельного
/// `onto`. Угол (рад) — наименьший по модулю, `flip` — в другую сторону.
pub fn align_axis(pl: Plane3, onto: Proj, h: f64, flip: bool) -> Result<(Line3, f64), String> {
    let e = proj_normal(onto);
    let u = pl.n.cross(e);
    if u.len() < 1e-9 {
        return Err(format!("плоскость параллельна {} — она уже в натуральную величину", onto.name()));
    }
    let c = pl.n.dot(e);
    let det = 1.0 - c * c;
    let p0 = pl.n * ((pl.d - c * h) / det) + e * ((h - c * pl.d) / det);
    // поворот вокруг k = u/|u| переводит n в e на угол θ ∈ (0, π), в −e — на θ − π
    let th = u.len().atan2(c);
    let small = if th <= std::f64::consts::FRAC_PI_2 { th } else { th - std::f64::consts::PI };
    let ang = if flip { if small > 0.0 { small - std::f64::consts::PI } else { small + std::f64::consts::PI } } else { small };
    Ok((Line3 { p: p0, d: u.normalized() }, ang))
}

/// Плоскость проекций, перпендикулярно которой направлена ось вращения.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotPlane {
    Main(Proj),
    Aux(Id),
}

impl RotPlane {
    /// Рамка плоскости (для доп. плоскости — из вычисленной геометрии).
    pub fn frame(self, g: &HashMap<Id, Geo>) -> Option<Frame> {
        match self {
            RotPlane::Main(pr) => Some(Frame::main(pr)),
            RotPlane::Aux(id) => match g.get(&id) {
                Some(Geo::Aux(ag)) => Some(ag.frame),
                _ => None,
            },
        }
    }
}

/// Ориентация поля плоскости на эпюре: +1 или −1 (зеркальное).
fn frame_det(f: &Frame) -> f64 {
    if f.du.0 * f.dv.1 - f.du.1 * f.dv.0 < 0.0 { -1.0 } else { 1.0 }
}

/// Поворот точки `p` вокруг оси через `c`, перпендикулярной плоскости с рамкой `f`,
/// на `deg` градусов против часовой стрелки на эпюре.
pub fn rotate_point(f: &Frame, c: V3, p: V3, deg: f64) -> V3 {
    // поворот в координатах поля на φ выглядит на эпюре как поворот на φ·det
    // (ось y эпюра направлена вниз, как на экране)
    let phi = -deg.to_radians() * frame_det(f);
    let k = f.eu.cross(f.ev).normalized();
    let v = p - c;
    let (sn, cs) = phi.sin_cos();
    c + v * cs + k.cross(v) * sn + k * (k.dot(v) * (1.0 - cs))
}

/// Плоскопараллельное перемещение точки `p`: поворот вокруг оси через `c` ⊥ плоскости
/// с рамкой `f` на `deg` градусов и сдвиг ∥ этой плоскости на `shift` (смещение
/// проекции на эпюре).
pub fn move_point(f: &Frame, c: V3, p: V3, deg: f64, shift: (f64, f64)) -> V3 {
    rotate_point(f, c, p, deg) + f.eu * dot2(shift, f.du) + f.ev * dot2(shift, f.dv)
}

/// Угол поворота (в градусах, наименьший по модулю), после которого проекция
/// отрезка `a`–`b` на плоскость станет параллельной оси проекций (направлению `du`).
pub fn align_angle(f: &Frame, a: V3, b: V3) -> Option<f64> {
    let (sa, sb) = (f.st(a), f.st(b));
    let d = (sb.0 - sa.0, sb.1 - sa.1);
    if d.0.hypot(d.1) < 1e-9 {
        return None;
    }
    let mut phi = -d.1.atan2(d.0).to_degrees();
    if phi > 90.0 {
        phi -= 180.0;
    } else if phi <= -90.0 {
        phi += 180.0;
    }
    Some(-phi * frame_det(f))
}

/// Ограничение оси дополнительной плоскости проекций.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuxAlign {
    /// Прямая (отрезок) или — если задано `to` — первая из двух точек.
    pub line: Id,
    /// Вторая точка: направление задаётся прямой через проекции `line` и `to`.
    #[serde(default)]
    pub to: Option<Id>,
    /// false — ось ∥ проекции прямой, true — ⊥.
    pub perp: bool,
    /// Ось направлена против направления прямой (фиксируется при наложении связи,
    /// чтобы ось не «перескакивала» при повороте прямой).
    #[serde(default)]
    pub flip: bool,
}

impl AuxAlign {
    pub fn refs(&self) -> Vec<Id> {
        std::iter::once(self.line).chain(self.to).collect()
    }
}

/// Линия плоскости: главные линии и линии наибольшего наклона.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaneLineKind {
    /// Горизонталь h (∥ π₁).
    H,
    /// Фронталь f (∥ π₂).
    F,
    /// Профильная прямая p (∥ π₃).
    P,
    /// Линия наибольшего наклона к π₁ (линия ската): ⊥ горизонталям плоскости.
    SlopeH,
    /// Линия наибольшего наклона к π₂: ⊥ фронталям плоскости.
    SlopeV,
}

impl PlaneLineKind {
    pub const ALL: [PlaneLineKind; 5] =
        [PlaneLineKind::H, PlaneLineKind::F, PlaneLineKind::P, PlaneLineKind::SlopeH, PlaneLineKind::SlopeV];
    pub fn title(self) -> &'static str {
        match self {
            PlaneLineKind::H => "горизонталь h (∥ π₁)",
            PlaneLineKind::F => "фронталь f (∥ π₂)",
            PlaneLineKind::P => "профильная прямая p (∥ π₃)",
            PlaneLineKind::SlopeH => "линия наибольшего наклона к π₁ (ската)",
            PlaneLineKind::SlopeV => "линия наибольшего наклона к π₂",
        }
    }
    /// Нормаль к плоскости проекций, к которой линия параллельна или наклонена.
    fn level(self) -> V3 {
        match self {
            PlaneLineKind::H | PlaneLineKind::SlopeH => V3::Z,
            PlaneLineKind::F | PlaneLineKind::SlopeV => V3::Y,
            PlaneLineKind::P => V3::X,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Point,
    Linear,
    Plane,
    Curve,
    Surface,
    /// Дополнительная плоскость проекций.
    Aux,
    /// Построение только на эпюре (в 3D не показывается).
    Epure,
}

impl Def {
    pub fn kind(&self) -> Kind {
        match self {
            Def::Point { .. }
            | Def::PointLL { .. }
            | Def::PointLP { .. }
            | Def::PointRot { .. }
            | Def::PointMove { .. }
            | Def::PointAlign { .. }
            | Def::PointLS { .. }
            | Def::PointSurf { .. }
            | Def::PointFoot { .. } => Kind::Point,
            Def::Segment { .. }
            | Def::Line { .. }
            | Def::LinePP { .. }
            | Def::LinePerp { .. }
            | Def::LinePar { .. }
            | Def::PlaneLine { .. }
            | Def::LineNormal { .. } => Kind::Linear,
            Def::Circle { .. }
            | Def::Circle3P { .. }
            | Def::Spline { .. }
            | Def::Bezier { .. }
            | Def::CurveEq { .. }
            | Def::CircleCPP { .. }
            | Def::Arc3P { .. }
            | Def::ArcC { .. }
            | Def::SurfSection { .. }
            | Def::SurfInter { .. } => Kind::Curve,
            Def::SurfCyl { .. }
            | Def::SurfCone { .. }
            | Def::SurfRuled { .. }
            | Def::SurfRev { .. }
            | Def::Sphere { .. }
            | Def::SphereCP { .. }
            | Def::Ellipsoid { .. }
            | Def::SurfLoft { .. }
            | Def::SurfSweep { .. }
            | Def::Torus { .. }
            | Def::Pyramid { .. }
            | Def::Prism { .. } => Kind::Surface,
            Def::AuxProj { .. } => Kind::Aux,
            Def::TrueLen { .. }
            | Def::EpLine { .. }
            | Def::Dim { .. }
            | Def::Note { .. }
            | Def::SectionTrue { .. }
            | Def::Unfold { .. } => Kind::Epure,
            _ => Kind::Plane,
        }
    }

    pub fn deps(&self) -> Vec<Id> {
        match *self {
            Def::Circle { c, .. } | Def::Sphere { c, .. } | Def::Torus { c, .. } => vec![c],
            Def::Circle3P { a, b, c } | Def::Arc3P { a, b, c } => vec![a, b, c],
            Def::CircleCPP { c, a, b } | Def::ArcC { c, a, b, .. } => vec![c, a, b],
            Def::SphereCP { c, p } => vec![c, p],
            Def::Ellipsoid { c, .. } => vec![c],
            Def::SurfLoft { ref sects } => sects.clone(),
            Def::SurfSweep { sect, ref guides } => std::iter::once(sect).chain(guides.iter().copied()).collect(),
            Def::Spline { ref pts, .. } | Def::Bezier { ref pts } => pts.clone(),
            Def::CurveEq { origin, .. } => origin.into_iter().collect(),
            Def::SurfCyl { dir, genr, bound } => std::iter::once(dir).chain([genr]).chain(bound).collect(),
            Def::SurfCone { dir, apex } => vec![dir, apex],
            Def::SurfRuled { a, b } => vec![a, b],
            Def::SurfRev { axis, genr } => vec![axis, genr],
            Def::AuxProj { parent, align, .. } => parent.into_iter().chain(align.map(|a| a.refs()).unwrap_or_default()).collect(),
            Def::Point { .. } | Def::PlaneLevel { .. } | Def::PlaneTraces { .. } => vec![],
            Def::PointFoot { p, to } | Def::LinePerp { p, to } => vec![p, to],
            Def::LinePar { p, line } => vec![p, line],
            Def::PlaneLine { plane, p, .. } => vec![plane, p],
            Def::PlaneTangent { surf, p } | Def::LineNormal { surf, p } => vec![surf, p],
            Def::PointAlign { p, plane, level, .. } => [p, plane].into_iter().chain(level).collect(),
            Def::TrueLen { seg, field, .. } => match field {
                RotPlane::Aux(a) => vec![seg, a],
                RotPlane::Main(_) => vec![seg],
            },
            Def::EpLine { a, b, .. } | Def::Dim { a, b, .. } => a.refs().into_iter().chain(b.refs()).collect(),
            Def::Note { at, leader, .. } => at.refs().into_iter().chain(leader.map(|l| l.refs()).unwrap_or_default()).collect(),
            Def::PointRot { p, c, plane, .. } | Def::PointMove { p, c, plane, .. } => match plane {
                RotPlane::Aux(a) => vec![p, c, a],
                RotPlane::Main(_) => vec![p, c],
            },
            Def::PointLL { a, b } | Def::Segment { a, b } | Def::Line { a, b } | Def::LinePP { a, b } | Def::PlaneLL { a, b } => vec![a, b],
            Def::PointLP { line, plane } => vec![line, plane],
            Def::SectionTrue { sect, .. } => vec![sect],
            Def::Pyramid { ref base, apex } => base.iter().copied().chain([apex]).collect(),
            Def::Prism { ref base, top } => base.iter().copied().chain([top]).collect(),
            Def::Unfold { solid, .. } => vec![solid],
            Def::SurfSection { surf, plane } => vec![surf, plane],
            Def::SurfInter { a, b, .. } => vec![a, b],
            Def::PointLS { line, surf, .. } => vec![line, surf],
            Def::PointSurf { surf, .. } => vec![surf],
            Def::Plane3P { a, b, c } => vec![a, b, c],
            Def::PlanePL { p, line } | Def::PlanePerp { p, line } => vec![p, line],
            Def::PlaneProj { line, .. } => vec![line],
            Def::PlanePar { p, plane } => vec![p, plane],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    pub name: String,
    pub def: Def,
    #[serde(default = "default_color")]
    pub color: [u8; 3],
    #[serde(default = "yes")]
    pub visible: bool,
    /// Не показывать в 3D (только на эпюре).
    #[serde(default)]
    pub hide3d: bool,
    /// Пояснение к шагу построения (показывается при пошаговом просмотре).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Комментарии пользователей и ИИ-агентов к этому шагу построения.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
}

/// Комментарий к шагу учебного разбора.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    /// Автор (имя пользователя или агента).
    pub author: String,
    pub text: String,
    /// Оставлен ИИ-агентом (через `window.projectDraft` или в JSON сцены).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ai: bool,
    /// Время (UTC, ISO 8601), если известно.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub time: String,
}

/// Текущее время UTC в виде «2026-12-10T09:30:00Z».
pub fn now_iso() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let s: String = js_sys::Date::new_0().to_iso_string().into();
        // без миллисекунд
        match s.split_once('.') {
            Some((a, _)) => format!("{a}Z"),
            None => s,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
        iso_from_unix(t)
    }
}

/// Дата и время UTC по секундам от 1970-01-01 (алгоритм «civil from days»).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn iso_from_unix(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Вычисленная геометрия объекта.
#[derive(Clone, Debug)]
pub enum Geo {
    Point(V3),
    Segment(V3, V3),
    Line(Line3),
    /// Плоскость + опорные точки (например, треугольник ABC), если есть.
    Plane(Plane3, Vec<V3>),
    /// Кривая: ломаная (плотная дискретизация) и признак замкнутости.
    Curve(Vec<V3>, bool),
    /// Несколько ломаных (сечение, линия пересечения могут состоять из нескольких частей).
    Curves(Vec<(Vec<V3>, bool)>),
    Surface(Box<SurfGeo>),
    /// Многогранник.
    Poly(Box<sf::PolyGeo>),
    /// Развёртка на эпюре.
    Sheet(Box<crate::unfold::Sheet>),
    Aux(Box<AuxGeo>),
    /// Построение только на эпюре: отрезки в координатах эпюра, штриховые ли.
    Flat(Vec<((f64, f64), (f64, f64))>, bool),
    Invalid(String),
}

/// Плоскость проекций вместе с её положением на эпюре («рамка»).
///
/// Точка плоскости с координатами поля (s, t) — это `o3 + eu·s + ev·t` в
/// пространстве и `o2 + du·s + dv·t` на эпюре (в единицах длины, ось экрана
/// y направлена вниз, начало — точка O). Совмещение плоскости с эпюром —
/// поворот без искажений, поэтому `du`, `dv` — ортонормированная пара.
/// `n` — нормаль к плоскости, направленная к объектам: «высота» точки над
/// плоскостью — это расстояние её следующей проекции от новой оси.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub o3: V3,
    pub eu: V3,
    pub ev: V3,
    pub n: V3,
    pub o2: (f64, f64),
    pub du: (f64, f64),
    pub dv: (f64, f64),
}

fn dot2(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

impl Frame {
    /// Основные плоскости проекций: π₁ (x, y), π₂ (x, z), π₃ (y, z).
    pub fn main(pr: Proj) -> Frame {
        match pr {
            Proj::H => Frame { o3: V3::ZERO, eu: V3::X, ev: V3::Y, n: V3::Z, o2: (0.0, 0.0), du: (-1.0, 0.0), dv: (0.0, 1.0) },
            Proj::V => Frame { o3: V3::ZERO, eu: V3::X, ev: V3::Z, n: V3::Y, o2: (0.0, 0.0), du: (-1.0, 0.0), dv: (0.0, -1.0) },
            Proj::W => Frame { o3: V3::ZERO, eu: V3::Y, ev: V3::Z, n: V3::X, o2: (0.0, 0.0), du: (1.0, 0.0), dv: (0.0, -1.0) },
        }
    }
    /// Координаты поля (s, t) проекции точки.
    pub fn st(&self, a: V3) -> (f64, f64) {
        let r = a - self.o3;
        (r.dot(self.eu), r.dot(self.ev))
    }
    /// Точка эпюра по координатам поля.
    pub fn epure(&self, st: (f64, f64)) -> (f64, f64) {
        (self.o2.0 + self.du.0 * st.0 + self.dv.0 * st.1, self.o2.1 + self.du.1 * st.0 + self.dv.1 * st.1)
    }
    /// Проекция точки на эпюре.
    pub fn epure_of(&self, a: V3) -> (f64, f64) {
        self.epure(self.st(a))
    }
    /// Координаты поля по точке эпюра.
    pub fn st_of(&self, w: (f64, f64)) -> (f64, f64) {
        let r = (w.0 - self.o2.0, w.1 - self.o2.1);
        (dot2(r, self.du), dot2(r, self.dv))
    }
    /// Точка пространства в плоскости по координатам поля.
    pub fn point3(&self, st: (f64, f64)) -> V3 {
        self.o3 + self.eu * st.0 + self.ev * st.1
    }

    /// Новая плоскость проекций ⊥ этой, с осью через точки поля `p`, `q`.
    /// `side` — с какой стороны оси (по нормали к ней) откладываются новые проекции.
    pub fn child(&self, p: (f64, f64), q: (f64, f64), side: f64) -> Option<Frame> {
        let (p3, q3) = (self.point3(p), self.point3(q));
        let l = (q3 - p3).len();
        if l < 1e-9 {
            return None;
        }
        let eu = (q3 - p3) / l;
        let (p2, q2) = (self.epure(p), self.epure(q));
        let du = ((q2.0 - p2.0) / l, (q2.1 - p2.1) / l);
        let side = if side < 0.0 { -1.0 } else { 1.0 };
        let dv = (-du.1 * side, du.0 * side);
        // направление к объектам — в базовой плоскости, против новых проекций
        let back = self.st_of((p2.0 - dv.0, p2.1 - dv.1));
        let n = (self.point3(back) - p3).normalized();
        Some(Frame { o3: p3, eu, ev: self.n, n, o2: p2, du, dv })
    }

    /// Сторона для новых проекций: противоположная той, где лежат проекции
    /// `points` на этой плоскости (так плоскость «поворачивается» от объектов).
    pub fn auto_side(&self, p: (f64, f64), q: (f64, f64), points: &[V3]) -> f64 {
        let Some(f) = self.child(p, q, 1.0) else { return 1.0 };
        let sum: f64 = points
            .iter()
            .map(|a| {
                let w = self.epure_of(*a);
                dot2((w.0 - f.o2.0, w.1 - f.o2.1), f.dv)
            })
            .sum();
        if sum > 0.0 { -1.0 } else { 1.0 }
    }
}

/// Единичное направление проекции прямой (или прямой через две точки) в поле
/// базовой плоскости. `None` — проекция вырождена.
pub fn align_dir(al: &AuxAlign, base: &Frame, g: &HashMap<Id, Geo>) -> Option<(f64, f64)> {
    let (a, b) = match al.to {
        Some(to) => (g.get(&al.line)?.as_point()?, g.get(&to)?.as_point()?),
        None => {
            let l = g.get(&al.line)?.as_line()?;
            (l.p, l.p + l.d.normalized() * 100.0)
        }
    };
    let (a, b) = (base.st(a), base.st(b));
    let (du, dv) = (b.0 - a.0, b.1 - a.1);
    let len = du.hypot(dv);
    (len > 1e-6).then(|| (du / len, dv / len))
}

/// Точка пространства по двум проекциям на взаимно перпендикулярных плоскостях
/// (точки эпюра `e1` в поле `f1` и `e2` в поле `f2`): положение в первой
/// плоскости берётся из `e1`, удаление от неё — из `e2`.
pub fn point_from_projections(f1: &Frame, e1: (f64, f64), f2: &Frame, e2: (f64, f64)) -> V3 {
    let q1 = f1.point3(f1.st_of(e1));
    let q2 = f2.point3(f2.st_of(e2));
    let n1 = f1.eu.cross(f1.ev).normalized();
    q1 + n1 * (q2 - q1).dot(n1)
}

/// Обозначение того, с чем связана ось: «AB» / «A′B′» (`idx` — номер поля для штрихов).
pub fn align_name(scene: &Scene, al: &AuxAlign, idx: Option<u8>) -> String {
    al.refs()
        .iter()
        .map(|id| {
            let n = scene.get(*id).map(|o| o.name.clone()).unwrap_or("?".into());
            match idx {
                Some(i) => crate::names::sub(&n, i),
                None => n,
            }
        })
        .collect()
}

/// Вычисленная дополнительная плоскость проекций.
#[derive(Clone, Copy, Debug)]
pub struct AuxGeo {
    pub plane: Plane3,
    /// Рамка самой плоскости и рамка базовой плоскости.
    pub frame: Frame,
    pub base_frame: Frame,
    /// Базовая плоскость: основная (`base`) или дополнительная (`parent`).
    pub base: Proj,
    pub parent: Option<Id>,
}

impl AuxGeo {
    /// Ортогональная проекция точки на плоскость (в пространстве).
    pub fn foot(&self, a: V3) -> V3 {
        a - self.plane.n * self.plane.signed_dist(a)
    }
}

impl Geo {
    pub fn as_line(&self) -> Option<Line3> {
        match *self {
            Geo::Segment(a, b) => Some(Line3 { p: a, d: b - a }),
            Geo::Line(l) => Some(l),
            _ => None,
        }
    }
    pub fn as_point(&self) -> Option<V3> {
        match *self {
            Geo::Point(p) => Some(p),
            _ => None,
        }
    }
    /// Характерная точка объекта — куда указывает выноска: сама точка, середина
    /// отрезка, опорная точка прямой, центр фигуры плоскости, средняя точка кривой,
    /// середина сетки поверхности, центр многогранника.
    pub fn anchor(&self) -> Option<V3> {
        let mid = |v: &[V3]| v.get(v.len() / 2).copied();
        let centroid = |v: &[V3]| (!v.is_empty()).then(|| v.iter().fold(V3::ZERO, |s, &p| s + p) * (1.0 / v.len() as f64));
        match self {
            Geo::Point(p) => Some(*p),
            Geo::Segment(a, b) => Some((*a + *b) * 0.5),
            Geo::Line(l) => Some(l.p),
            Geo::Plane(_, pts) => centroid(pts),
            Geo::Curve(p, _) => mid(p),
            Geo::Curves(v) => v.first().and_then(|c| mid(&c.0)),
            Geo::Surface(s) => s.grid.get(s.grid.len() / 2).and_then(|r| mid(r)),
            Geo::Poly(p) => centroid(&p.verts),
            _ => None,
        }
    }
    /// Линия как ломаная: отрезок или кривая (для направляющих поверхностей).
    pub fn as_path(&self) -> Option<(Vec<V3>, bool)> {
        match self {
            Geo::Segment(a, b) => Some((vec![*a, *b], false)),
            Geo::Curve(p, c) => Some((p.clone(), *c)),
            // самая длинная часть
            Geo::Curves(v) => {
                v.iter().max_by(|a, b| crate::sections::poly_len(&a.0, a.1).total_cmp(&crate::sections::poly_len(&b.0, b.1))).cloned()
            }
            _ => None,
        }
    }
    /// Части линии: кривая — одна, сечение — несколько.
    pub fn parts(&self) -> Option<Vec<(&[V3], bool)>> {
        match self {
            Geo::Curve(p, c) => Some(vec![(p.as_slice(), *c)]),
            Geo::Curves(v) => Some(v.iter().map(|(p, c)| (p.as_slice(), *c)).collect()),
            _ => None,
        }
    }
    pub fn as_plane(&self) -> Option<Plane3> {
        match self {
            Geo::Plane(p, _) => Some(*p),
            Geo::Aux(a) => Some(a.plane),
            _ => None,
        }
    }
}

/// Версия формата сцены (JSON). Увеличивается, когда старые сцены нужно
/// преобразовывать при чтении: шаги — в [`Scene::migrate_json`] (до разбора) и
/// [`Scene::migrate`] (после). Сцена без поля `version` — версии 0.
///
/// * 0 — до появления версии;
/// * 1 — поле `version`; доп. плоскости «π₄», а не «П₄».
pub const FORMAT_VERSION: u64 = 1;

/// Поле `version` сцены: при записи — всегда текущая версия [`FORMAT_VERSION`];
/// при чтении версию проверяет [`Scene::from_json`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FormatVersion;

impl Serialize for FormatVersion {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(FORMAT_VERSION)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    #[serde(rename = "version", skip_deserializing)]
    pub format: FormatVersion,
    pub objects: Vec<Object>,
    /// Следующий свободный номер; если не задан (сцена написана вручную), вычисляется при загрузке.
    #[serde(default)]
    pub next_id: Id,
    #[serde(default)]
    pub constraints: Vec<Constraint>,
    /// Лист чертежа: формат, масштаб, основная надпись.
    #[serde(default)]
    pub sheet: crate::sheet::SheetDoc,
    /// Условие задачи / описание примера (показывается в начале пошагового просмотра).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// Комментарии к условию (нулевому шагу пошагового просмотра).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
}

fn default_color() -> [u8; 3] {
    [38, 139, 210]
}

fn yes() -> bool {
    true
}

const PALETTE: [[u8; 3]; 8] =
    [[220, 50, 47], [38, 139, 210], [133, 153, 0], [211, 54, 130], [203, 75, 22], [42, 161, 152], [108, 113, 196], [181, 137, 0]];

const PLANE_NAMES: [&str; 12] = ["α", "β", "γ", "δ", "ε", "ζ", "θ", "λ", "μ", "σ", "τ", "ω"];

impl Scene {
    pub fn get(&self, id: Id) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    /// Шаги пошагового просмотра: видимые объекты в порядке построения.
    pub fn steps(&self) -> Vec<Id> {
        self.objects.iter().filter(|o| o.visible).map(|o| o.id).collect()
    }

    /// Комментарии шага: `None` — условие (шаг 0), иначе объект.
    pub fn comments_mut(&mut self, step: Option<Id>) -> Option<&mut Vec<Comment>> {
        match step {
            None => Some(&mut self.comments),
            Some(id) => self.get_mut(id).map(|o| &mut o.comments),
        }
    }

    /// Найти шаг по обозначению: номер шага («0» — условие, «3» — третий шаг) или имя объекта.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn step_by_label(&self, label: &str) -> Result<Option<Id>, String> {
        let l = label.trim();
        if l.is_empty() || l == "about" || l == "условие" {
            return Ok(None);
        }
        if let Ok(k) = l.parse::<usize>() {
            let steps = self.steps();
            return match k {
                0 => Ok(None),
                _ => steps.get(k - 1).map(|id| Some(*id)).ok_or_else(|| format!("нет шага {k} (всего {})", steps.len())),
            };
        }
        self.objects.iter().find(|o| o.name == l).map(|o| Some(o.id)).ok_or_else(|| format!("нет объекта «{l}»"))
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    /// Прочитать сцену из JSON (файл, ссылка, вставленный текст) с проверкой
    /// версии формата и преобразованием старых сцен.
    pub fn from_json(text: &str) -> Result<Scene, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("не JSON: {e}"))?;
        Self::from_value(v)
    }

    /// То же для разобранного JSON.
    pub fn from_value(mut v: serde_json::Value) -> Result<Scene, String> {
        Self::migrate_json(&mut v)?;
        let mut s: Scene = serde_json::from_value(v).map_err(|e| e.to_string())?;
        s.migrate();
        Ok(s)
    }

    /// Версия формата сцены в JSON (0 — поля нет).
    pub fn json_version(v: &serde_json::Value) -> Result<u64, String> {
        match v.get("version") {
            None | Some(serde_json::Value::Null) => Ok(0),
            Some(x) => x.as_u64().ok_or_else(|| format!("version должно быть целым числом, а не {x}")),
        }
    }

    /// Проверить версию и преобразовать JSON старой сцены до разбора (переименованные
    /// поля и т. п.). Сцену более новой версии не читаем: поля, которых эта версия
    /// приложения не знает, потерялись бы молча.
    pub fn migrate_json(v: &mut serde_json::Value) -> Result<(), String> {
        let ver = Self::json_version(v)?;
        if ver > FORMAT_VERSION {
            return Err(format!(
                "сцена сохранена более новой версией приложения (формат {ver}, эта версия читает до {FORMAT_VERSION}). \
                 Обновите страницу (Ctrl+F5)"
            ));
        }
        if !v.is_object() {
            return Err("сцена должна быть объектом JSON".into());
        }
        // 0 → 1: в JSON ничего не меняется (имена плоскостей — в migrate)
        Ok(())
    }

    /// Преобразования после разбора, общие для всех версий: next_id, если его нет
    /// (сцена написана вручную или ИИ-агентом), старые имена доп. плоскостей «П₄» → «π₄».
    pub fn migrate(&mut self) {
        // сцена, написанная вручную (или ИИ-агентом), может не задавать next_id
        let free = self.objects.iter().map(|o| o.id + 1).max().unwrap_or(0);
        self.next_id = self.next_id.max(free);
        for o in self.objects.iter_mut().filter(|o| o.def.kind() == Kind::Aux) {
            if let Some(rest) = o.name.strip_prefix('П')
                && rest.chars().next().is_some_and(|c| ('₀'..='₉').contains(&c))
            {
                o.name = format!("π{rest}");
            }
        }
    }

    /// Сдвинуть ось доп. плоскости `id` на вектор `d` в координатах поля базовой
    /// плоскости. Плоскости, построенные от неё, заданы в её поле и сдвигаются вместе с ней.
    pub fn shift_aux(&mut self, id: Id, d: (f64, f64)) {
        if let Some(Object { def: Def::AuxProj { p, q, .. }, .. }) = self.get_mut(id) {
            for v in [p, q] {
                v[0] += d.0;
                v[1] += d.1;
            }
        }
    }

    /// Свободное имя на основе `base`: само `base`, иначе `base1`, `base2`…
    pub fn free_name(&self, base: &str) -> String {
        let names: std::collections::HashSet<&str> = self.objects.iter().map(|o| o.name.as_str()).collect();
        if !names.contains(base) {
            return base.to_string();
        }
        (1..).map(|i| format!("{base}{i}")).find(|n| !names.contains(n.as_str())).unwrap()
    }

    /// Свободное имя для нового объекта данного вида.
    pub fn suggest_name(&self, k: Kind) -> String {
        let names: std::collections::HashSet<&str> = self.objects.iter().map(|o| o.name.as_str()).collect();
        let taken = |n: &str| names.contains(n);
        let candidates: Vec<String> = match k {
            Kind::Point => ('A'..='Z').filter(|c| *c != 'O').map(|c| c.to_string()).collect(),
            Kind::Linear => ('a'..='z').filter(|c| !matches!(c, 'x' | 'y' | 'z' | 'o')).map(|c| c.to_string()).collect(),
            Kind::Plane => PLANE_NAMES.iter().map(|s| s.to_string()).collect(),
            Kind::Curve => ["k", "l", "n", "q", "r", "s", "t", "u", "v", "w"].iter().map(|s| s.to_string()).collect(),
            Kind::Aux => ["π₄", "π₅", "π₆", "π₇", "π₈"].iter().map(|s| s.to_string()).collect(),
            Kind::Epure => (1..=9).map(|i| format!("c{}", crate::names::subscript(i))).collect(),
            Kind::Surface => ["Φ", "Ψ", "Ω", "Λ", "Θ", "Δ", "Γ", "Ξ"].iter().map(|s| s.to_string()).collect(),
        };
        for round in 0.. {
            for c in &candidates {
                let n = if round == 0 { c.clone() } else { format!("{c}{round}") };
                if !taken(&n) {
                    return n;
                }
            }
        }
        unreachable!()
    }

    pub fn add(&mut self, name: String, def: Def) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        let name = if name.trim().is_empty() { self.suggest_name(def.kind()) } else { name.trim().to_string() };
        let color = PALETTE[(id as usize) % PALETTE.len()];
        self.objects.push(Object { id, name, def, color, visible: true, hide3d: false, note: String::new(), comments: Vec::new() });
        id
    }

    /// Все объекты, зависящие (прямо или косвенно) от `id`, включая его самого.
    pub fn dependents(&self, id: Id) -> Vec<Id> {
        let mut out = vec![id];
        for o in &self.objects {
            if o.def.deps().iter().any(|d| out.contains(d)) {
                out.push(o.id);
            }
        }
        out
    }

    pub fn remove_cascade(&mut self, id: Id) {
        let dead = self.dependents(id);
        self.objects.retain(|o| !dead.contains(&o.id));
        self.constraints.retain(|c| !c.kind.refs().iter().any(|r| dead.contains(r)));
    }

    pub fn add_constraint(&mut self, kind: CKind, proj: Proj) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        self.constraints.push(Constraint { id, kind, proj, enabled: true });
        id
    }

    /// Номер дополнительной плоскости проекций (π₄ → 4, π₅ → 5…).
    pub fn aux_index(&self, id: Id) -> u8 {
        let k = self.objects.iter().take_while(|o| o.id != id).filter(|o| o.def.kind() == Kind::Aux).count();
        4 + k.min(4) as u8
    }

    /// Характерный размер сцены (для допусков).
    fn scale(&self) -> f64 {
        let mut s: f64 = 1.0;
        for o in &self.objects {
            if let Def::Point { p } = o.def {
                s = s.max(p.x.abs()).max(p.y.abs()).max(p.z.abs());
            }
        }
        s
    }

    pub fn evaluate(&self) -> HashMap<Id, Geo> {
        let tol = 1e-6 * self.scale();
        let mut g: HashMap<Id, Geo> = HashMap::new();
        for o in &self.objects {
            let geo = eval_def(&o.def, &g, self, tol);
            g.insert(o.id, geo);
        }
        g
    }

    pub fn describe(&self, def: &Def) -> String {
        let n = |id: Id| self.get(id).map(|o| o.name.clone()).unwrap_or_else(|| "?".into());
        match *def {
            Def::Point { p } => format!("({}; {}; {})", fmt(p.x), fmt(p.y), fmt(p.z)),
            Def::PointLL { a, b } => format!("{} ∩ {}", n(a), n(b)),
            Def::TrueLen { seg, field, .. } => format!(
                "натуральная величина {} методом прямоугольного треугольника на {}",
                n(seg),
                match field {
                    RotPlane::Main(pr) => pr.name().to_string(),
                    RotPlane::Aux(a) => n(a),
                }
            ),
            Def::Dim { a, b, ref text, .. } | Def::Note { at: a, leader: Some(b), ref text } => {
                let e = |p: EpPt| match p {
                    EpPt::Fixed(w) => format!("({}; {})", fmt(w[0]), fmt(w[1])),
                    EpPt::On(id, RotPlane::Main(pr)) => format!(
                        "{}{}",
                        n(id),
                        match pr {
                            Proj::H => "′",
                            Proj::V => "″",
                            Proj::W => "‴",
                        }
                    ),
                    EpPt::On(id, RotPlane::Aux(a)) => format!("{} на {}", n(id), n(a)),
                };
                if matches!(def, Def::Dim { .. }) {
                    format!("размер {} – {}{}", e(a), e(b), if text.is_empty() { String::new() } else { format!(": «{text}»") })
                } else {
                    format!("надпись «{text}» с выноской к {}", e(b))
                }
            }
            Def::Note { ref text, .. } => format!("надпись «{text}»"),
            Def::EpLine { a, b, dashed, ext } => {
                let e = |p: EpPt| match p {
                    EpPt::Fixed(w) => format!("({}; {})", fmt(w[0]), fmt(w[1])),
                    EpPt::On(id, RotPlane::Main(pr)) => format!(
                        "{}{}",
                        n(id),
                        match pr {
                            Proj::H => "′",
                            Proj::V => "″",
                            Proj::W => "‴",
                        }
                    ),
                    EpPt::On(id, RotPlane::Aux(a)) => format!("{} на {}", n(id), n(a)),
                };
                format!(
                    "{}{} на эпюре: {} – {}",
                    if ext { "прямая" } else { "линия" },
                    if dashed { " (штриховая)" } else { "" },
                    e(a),
                    e(b)
                )
            }
            Def::PointAlign { p, plane, onto, level, flip, frac, back } => format!(
                "{} {} {} (плоскость {}, ось — {}){}{}",
                n(p),
                if back { "возвращена из совмещения с" } else { "совмещена с" },
                onto.name(),
                n(plane),
                match level {
                    Some(k) => format!(
                        "{} через {}",
                        match onto {
                            Proj::H => "горизонталь",
                            Proj::V => "фронталь",
                            Proj::W => "профильная прямая",
                        },
                        n(k)
                    ),
                    None => "след".into(),
                },
                if flip { ", в другую сторону" } else { "" },
                if frac < 1.0 { format!(", поворот на {}%", fmt(frac * 100.0)) } else { String::new() }
            ),
            Def::PointRot { p, c, plane, angle } => format!(
                "{} повёрнута вокруг {} ⊥ {} на {}°",
                n(p),
                n(c),
                match plane {
                    RotPlane::Main(pr) => pr.name().to_string(),
                    RotPlane::Aux(a) => n(a),
                },
                fmt(angle)
            ),
            Def::PointMove { p, c, plane, angle, shift } => format!(
                "{} перемещена ∥ {} (опорная {}): поворот {}°, сдвиг ({}; {})",
                n(p),
                match plane {
                    RotPlane::Main(pr) => pr.name().to_string(),
                    RotPlane::Aux(a) => n(a),
                },
                n(c),
                fmt(angle),
                fmt(shift.0),
                fmt(shift.1)
            ),
            Def::PointLP { line, plane } => format!("{} ∩ {}", n(line), n(plane)),
            Def::SectionTrue { sect, onto, .. } => format!("натуральная величина сечения {} (совмещение с {})", n(sect), onto.name()),
            Def::SurfSection { surf, plane } => format!("сечение {} плоскостью {}", n(surf), n(plane)),
            Def::Pyramid { ref base, apex } => {
                format!("пирамида {}{}", base.iter().map(|i| n(*i)).collect::<String>(), n(apex))
            }
            Def::Prism { ref base, top } => {
                format!("призма {}, боковое ребро {}{}", base.iter().map(|i| n(*i)).collect::<String>(), n(base[0]), n(top))
            }
            Def::Unfold { solid, .. } => format!("развёртка {}", n(solid)),
            Def::SurfInter { a, b, method, .. } => {
                let m = crate::mediators::method_short(method);
                if m.is_empty() {
                    format!("линия пересечения {} ∩ {}", n(a), n(b))
                } else {
                    format!("линия пересечения {} ∩ {} ({m})", n(a), n(b))
                }
            }
            Def::PointLS { line, surf, index } => format!(
                "{} ∩ {} — {} точка",
                n(line),
                n(surf),
                match index {
                    0 => "1-я (вход)".to_string(),
                    1 => "2-я".to_string(),
                    i => format!("{}-я", i + 1),
                }
            ),
            Def::PointSurf { surf, proj, uv, back } => format!(
                "точка на {} по проекции на {} ({}; {}){}",
                n(surf),
                proj.name(),
                fmt(uv.0),
                fmt(uv.1),
                if back { ", невидимая" } else { "" }
            ),
            Def::Segment { a, b } => format!("отрезок [{}{}]", n(a), n(b)),
            Def::Line { a, b } => format!("прямая ({}{})", n(a), n(b)),
            Def::LinePP { a, b } => format!("{} ∩ {}", n(a), n(b)),
            Def::Plane3P { a, b, c } => format!("({}, {}, {})", n(a), n(b), n(c)),
            Def::PlanePL { p, line } => format!("({}, {})", n(p), n(line)),
            Def::PlaneLL { a, b } => format!("({}, {})", n(a), n(b)),
            Def::PlaneLevel { axis, value } => {
                let (title, c) = match axis {
                    Axis::Z => ("горизонтальная", "z"),
                    Axis::Y => ("фронтальная", "y"),
                    Axis::X => ("профильная", "x"),
                };
                format!("{title}, {c} = {}", fmt(value))
            }
            Def::PlaneProj { kind, line } => format!("{} ∋ {}", kind.title(), n(line)),
            Def::PlanePerp { p, line } => format!("∋ {}, ⊥ {}", n(p), n(line)),
            Def::PlanePar { p, plane } => format!("∋ {}, ∥ {}", n(p), n(plane)),
            Def::PlaneTraces { x, ah, af } => {
                format!("следами: X({}), h₀ под {}°, f₀ под {}° к оси x", fmt(x), fmt(ah), fmt(af))
            }
            Def::PlaneTangent { surf, p } => format!("касательная к {} в точке {}", n(surf), n(p)),
            Def::PointFoot { p, to } => format!("основание перпендикуляра из {} на {}", n(p), n(to)),
            Def::LinePerp { p, to } => format!("∋ {}, ⊥ {}", n(p), n(to)),
            Def::LinePar { p, line } => format!("∋ {}, ∥ {}", n(p), n(line)),
            Def::PlaneLine { plane, p, kind } => format!("{} плоскости {} через {}", kind.title(), n(plane), n(p)),
            Def::LineNormal { surf, p } => format!("нормаль к {} в точке {}", n(surf), n(p)),
            Def::Circle { c, axis, r } => {
                let lvl = match axis {
                    Axis::Z => "∥ π₁",
                    Axis::Y => "∥ π₂",
                    Axis::X => "∥ π₃",
                };
                format!("окружность ({}, R = {}) {lvl}", n(c), fmt(r))
            }
            Def::Circle3P { a, b, c } => format!("окружность ({}, {}, {})", n(a), n(b), n(c)),
            Def::CircleCPP { c, a, b } => format!("окружность: центр {}, через {}, в плоскости {}{}{}", n(c), n(a), n(c), n(a), n(b)),
            Def::Arc3P { a, b, c } => format!("дуга {} – {} – {}", n(a), n(b), n(c)),
            Def::ArcC { c, a, b, big } => {
                format!("дуга{}: центр {}, от {} до луча {}{}", if big { " (большая)" } else { "" }, n(c), n(a), n(c), n(b))
            }
            Def::SphereCP { c, p } => format!("сфера: центр {}, через {}", n(c), n(p)),
            Def::Ellipsoid { c, rx, ry, rz } => {
                format!("эллипсоид ({}, полуоси {} × {} × {})", n(c), fmt(rx), fmt(ry), fmt(rz))
            }
            Def::SurfLoft { ref sects } => {
                format!("по сечениям: {}", sects.iter().map(|p| n(*p)).collect::<Vec<_>>().join(", "))
            }
            Def::SurfSweep { sect, ref guides } => {
                format!("кинематическая: сечение {}, направляющие {}", n(sect), guides.iter().map(|p| n(*p)).collect::<Vec<_>>().join(", "))
            }
            Def::Spline { ref pts, closed } => {
                format!("кривая ({}){}", pts.iter().map(|p| n(*p)).collect::<Vec<_>>().join(", "), if closed { ", замкнутая" } else { "" })
            }
            Def::Bezier { ref pts } => format!(
                "кривая Безье {}-й степени ({})",
                pts.len().saturating_sub(1),
                pts.iter().map(|p| n(*p)).collect::<Vec<_>>().join(", ")
            ),
            Def::CurveEq { ref x, ref y, ref z, t0, t1, origin } => format!(
                "x = {x}, y = {y}, z = {z}; t ∈ [{}; {}]{}",
                fmt(t0),
                fmt(t1),
                origin.map(|o| format!(", от точки {}", n(o))).unwrap_or_default()
            ),
            Def::SurfCyl { dir, genr, bound } => match bound {
                Some(b) => format!("цилиндрическая: {}, ∥ {}, до {}", n(dir), n(genr), n(b)),
                None => format!("цилиндрическая: {}, образующая {}", n(dir), n(genr)),
            },
            Def::SurfCone { dir, apex } => format!("коническая: {}, вершина {}", n(dir), n(apex)),
            Def::SurfRuled { a, b } => format!("линейчатая: {} – {}", n(a), n(b)),
            Def::SurfRev { axis, genr } => format!("вращения: ось {}, образующая {}", n(axis), n(genr)),
            Def::Sphere { c, r } => format!("сфера ({}, R = {})", n(c), fmt(r)),
            Def::Torus { c, big, small, .. } => {
                format!("тор ({}, R = {}, r = {})", n(c), fmt(big), fmt(small))
            }
            Def::AuxProj { base, parent, .. } => {
                format!("доп. плоскость проекций ⊥ {}", parent.map(n).unwrap_or_else(|| base.name().to_string()))
            }
        }
    }

    /// Пример построения: пересечение прямой с плоскостью треугольника.
    pub fn demo() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(90.0, 15.0, 10.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(60.0, 55.0, 60.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(20.0, 10.0, 30.0) });
        let pl = s.add("α".into(), Def::Plane3P { a, b, c });
        let d = s.add("D".into(), Def::Point { p: V3::new(85.0, 50.0, 55.0) });
        let e = s.add("E".into(), Def::Point { p: V3::new(30.0, 20.0, 5.0) });
        let de = s.add("d".into(), Def::Segment { a: d, b: e });
        // Классическое решение: через d проводим вспомогательную
        // горизонтально-проецирующую плоскость Σ, строим линию пересечения
        // m = α ∩ Σ, искомая точка K = d ∩ m.
        let sigma = s.add("Σ".into(), Def::PlaneProj { kind: ProjKind::Horizontal, line: de });
        if let Some(o) = s.get_mut(sigma) {
            o.color = [140, 140, 150];
        }
        let m = s.add("m".into(), Def::LinePP { a: pl, b: sigma });
        s.add("K".into(), Def::PointLL { a: de, b: m });
        s
    }
}

impl Scene {
    /// Пример с ограничениями на эпюре: горизонталь AB заданной натуральной
    /// величины, параллельный ей отрезок CD (параллельность проекций в π₁ и π₂),
    /// точка K ∈ AB и перпендикуляр KE (прямой угол проецируется на π₁
    /// без искажения, так как AB — горизонталь).
    pub fn demo_constraints() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(95.0, 15.0, 30.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(40.0, 45.0, 35.0) });
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let c = s.add("C".into(), Def::Point { p: V3::new(90.0, 55.0, 60.0) });
        let d = s.add("D".into(), Def::Point { p: V3::new(50.0, 70.0, 70.0) });
        let cd = s.add("CD".into(), Def::Segment { a: c, b: d });
        let k = s.add("K".into(), Def::Point { p: V3::new(70.0, 30.0, 30.0) });
        let e = s.add("E".into(), Def::Point { p: V3::new(80.0, 55.0, 5.0) });
        let ke = s.add("KE".into(), Def::Segment { a: k, b: e });
        use Proj::{H, V};
        s.add_constraint(CKind::Fix { p: a }, V);
        s.add_constraint(CKind::Horizontal { a: ab, b: None }, V);
        s.add_constraint(CKind::Length { seg: ab, value: 60.0 }, H);
        s.add_constraint(CKind::Parallel { a: ab, b: cd }, H);
        s.add_constraint(CKind::Parallel { a: ab, b: cd }, V);
        s.add_constraint(CKind::Length { seg: cd, value: 35.0 }, H);
        s.add_constraint(CKind::Coincident { a: k, b: ab }, H);
        s.add_constraint(CKind::Coincident { a: k, b: ab }, V);
        s.add_constraint(CKind::Distance { a, b: k, value: 20.0 }, H);
        s.add_constraint(CKind::Perp { a: ab, b: ke }, H);
        s.add_constraint(CKind::Angle { a: ab, b: ke, value: 120.0 }, V);
        s
    }
}

impl Scene {
    /// Пример: поверхность по трём сечениям, кинематическая поверхность по двум
    /// направляющим, эллипсоид и дуги.
    /// Поставить развёртку `id` под чертежом (ниже поля π₁ и других развёрток), левее всего.
    pub fn place_unfold(&mut self, id: Id) -> Result<(), String> {
        let g = self.evaluate();
        let sheet_box = |sh: &crate::unfold::Sheet| {
            sh.outline
                .iter()
                .flat_map(|(a, b)| [*a, *b])
                .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |(x0, y0, x1, y1), p| (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1)))
        };
        let sh = match g.get(&id) {
            Some(Geo::Sheet(sh)) => sh,
            Some(Geo::Invalid(e)) => return Err(e.clone()),
            _ => return Err("не развёртка".into()),
        };
        let mut lo_u = f64::MAX;
        let mut hi_v: f64 = 0.0;
        for (oid, x) in &g {
            if *oid == id {
                continue;
            }
            let mut pts = Vec::new();
            match x {
                Geo::Sheet(o) => hi_v = hi_v.max(sheet_box(o).3),
                Geo::Point(p) => pts.push(*p),
                Geo::Segment(a, b) => pts.extend([*a, *b]),
                Geo::Curve(p, _) | Geo::Plane(_, p) => pts.extend(p.iter().copied()),
                Geo::Poly(pg) => pts.extend(pg.verts.iter().copied()),
                Geo::Surface(sg) => pts.extend(sg.points()),
                _ => {}
            }
            for p in pts {
                // поле π₁: x — влево, y — вниз
                lo_u = lo_u.min(-p.x);
                hi_v = hi_v.max(p.y);
            }
        }
        if lo_u == f64::MAX {
            lo_u = -100.0;
        }
        let b = sheet_box(sh);
        if let Some(Object { def: Def::Unfold { at, .. }, .. }) = self.get_mut(id) {
            *at = [at[0] + lo_u - b.0, at[1] + hi_v + 25.0 - b.1];
        }
        Ok(())
    }

    /// Многогранники: пирамида с сечением фронтально-проецирующей плоскостью и прямой,
    /// наклонная призма; развёртки с перенесёнными линиями.
    pub fn demo_poly() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(135.0, 15.0, 0.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(75.0, 8.0, 0.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(100.0, 62.0, 0.0) });
        let sp = s.add("S".into(), Def::Point { p: V3::new(108.0, 32.0, 62.0) });
        let pyr = s.add("Φ".into(), Def::Pyramid { base: vec![a, b, c], apex: sp });
        let p1 = s.add("1".into(), Def::Point { p: V3::new(150.0, 35.0, 12.0) });
        let p2 = s.add("2".into(), Def::Point { p: V3::new(60.0, 35.0, 40.0) });
        let t = s.add("t".into(), Def::Segment { a: p1, b: p2 });
        if let Some(o) = s.get_mut(t) {
            o.visible = false;
        }
        let pl = s.add("α".into(), Def::PlaneProj { kind: ProjKind::Frontal, line: t });
        s.add("m".into(), Def::SurfSection { surf: pyr, plane: pl });
        let d = s.add("D".into(), Def::Point { p: V3::new(150.0, 50.0, 8.0) });
        let e = s.add("E".into(), Def::Point { p: V3::new(70.0, 20.0, 30.0) });
        let de = s.add("d".into(), Def::Segment { a: d, b: e });
        s.add("K".into(), Def::PointLS { line: de, surf: pyr, index: 0 });
        s.add("L".into(), Def::PointLS { line: de, surf: pyr, index: 1 });
        let f = s.add("F".into(), Def::Point { p: V3::new(45.0, 15.0, 0.0) });
        let g = s.add("G".into(), Def::Point { p: V3::new(10.0, 22.0, 0.0) });
        let h = s.add("H".into(), Def::Point { p: V3::new(18.0, 55.0, 0.0) });
        let k = s.add("M".into(), Def::Point { p: V3::new(48.0, 52.0, 0.0) });
        let f1 = s.add("F₁".into(), Def::Point { p: V3::new(30.0, 20.0, 50.0) });
        let pr = s.add("Ψ".into(), Def::Prism { base: vec![f, g, h, k], top: f1 });
        if let Some(o) = s.get_mut(pr) {
            o.color = [38, 139, 210];
        }
        for solid in [pyr, pr] {
            let name = format!("{}₀", s.get(solid).map(|o| o.name.clone()).unwrap_or_default());
            let color = s.get(solid).map(|o| o.color).unwrap_or([0; 3]);
            let id = s.add(name, Def::Unfold { solid, at: [0.0, 0.0] });
            if let Some(o) = s.get_mut(id) {
                o.color = color;
            }
            let _ = s.place_unfold(id);
        }
        s
    }

    /// Позиционные задачи: сечение конуса плоскостью (с натуральной величиной),
    /// прямая ∩ конус, точка на конусе, линия пересечения сферы и цилиндра.
    pub fn demo_sections() -> Scene {
        let mut s = Scene::default();
        let n = s.add("N".into(), Def::Point { p: V3::new(100.0, 45.0, 0.0) });
        let k1 = s.add("k₁".into(), Def::Circle { c: n, axis: Axis::Z, r: 25.0 });
        let sp = s.add("S".into(), Def::Point { p: V3::new(100.0, 45.0, 60.0) });
        let cone = s.add("Λ".into(), Def::SurfCone { dir: k1, apex: sp });
        // фронтально-проецирующая плоскость, заданная следами
        let a = s.add("A".into(), Def::Point { p: V3::new(145.0, 45.0, 16.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(60.0, 45.0, 44.0) });
        let ab = s.add("a".into(), Def::Segment { a, b });
        if let Some(o) = s.get_mut(ab) {
            o.visible = false;
        }
        let pl = s.add("α".into(), Def::PlaneProj { kind: ProjKind::Frontal, line: ab });
        let sec = s.add("m".into(), Def::SurfSection { surf: cone, plane: pl });
        let t = s.add("m₀".into(), Def::SectionTrue { sect: sec, onto: Proj::H, flip: true });
        if let Some(o) = s.get_mut(t) {
            o.color = [214, 120, 30];
        }
        let d = s.add("D".into(), Def::Point { p: V3::new(150.0, 25.0, 8.0) });
        let e = s.add("E".into(), Def::Point { p: V3::new(55.0, 70.0, 36.0) });
        let de = s.add("d".into(), Def::Segment { a: d, b: e });
        s.add("K".into(), Def::PointLS { line: de, surf: cone, index: 0 });
        s.add("L".into(), Def::PointLS { line: de, surf: cone, index: 1 });
        s.add("M".into(), Def::PointSurf { surf: cone, proj: Proj::H, uv: (108.0, 36.0), back: false });
        let o = s.add("O₁".into(), Def::Point { p: V3::new(370.0, 40.0, 30.0) });
        let sph = s.add("Σ".into(), Def::Sphere { c: o, r: 24.0 });
        let q = s.add("Q".into(), Def::Point { p: V3::new(357.0, 40.0, 0.0) });
        let k2 = s.add("k₂".into(), Def::Circle { c: q, axis: Axis::Z, r: 13.0 });
        let g1 = s.add("G".into(), Def::Point { p: V3::new(395.0, 75.0, 0.0) });
        let g2 = s.add("H".into(), Def::Point { p: V3::new(395.0, 75.0, 62.0) });
        let g = s.add("g".into(), Def::Segment { a: g1, b: g2 });
        let cyl = s.add("Φ".into(), Def::SurfCyl { dir: k2, genr: g, bound: None });
        s.add("l".into(), Def::SurfInter { a: sph, b: cyl, method: InterMethod::None, meds: 5, step: 0 });
        s
    }

    /// Способы посредников: конус ∩ сфера — горизонтальные плоскости уровня,
    /// конус ∩ наклонный цилиндр (оси пересекаются) — концентрические сферы.
    pub fn demo_mediators() -> Scene {
        let mut s = Scene::default();
        // конус и сфера: плоскости уровня рассекают обе по окружностям
        let n = s.add("N".into(), Def::Point { p: V3::new(60.0, 45.0, 0.0) });
        let k1 = s.add("k₁".into(), Def::Circle { c: n, axis: Axis::Z, r: 30.0 });
        let sp = s.add("S".into(), Def::Point { p: V3::new(60.0, 45.0, 70.0) });
        let cone = s.add("Λ".into(), Def::SurfCone { dir: k1, apex: sp });
        let c = s.add("C".into(), Def::Point { p: V3::new(84.0, 45.0, 24.0) });
        let sph = s.add("Σ".into(), Def::Sphere { c, r: 20.0 });
        s.add("l".into(), Def::SurfInter { a: cone, b: sph, method: InterMethod::Planes(Axis::Z), meds: 5, step: 0 });
        // конус и наклонный цилиндр: оси пересекаются в точке O во фронтальной плоскости
        let m = s.add("M".into(), Def::Point { p: V3::new(200.0, 45.0, 0.0) });
        let k2 = s.add("k₂".into(), Def::Circle { c: m, axis: Axis::Z, r: 32.0 });
        let t = s.add("T".into(), Def::Point { p: V3::new(200.0, 45.0, 75.0) });
        let cone2 = s.add("Ω".into(), Def::SurfCone { dir: k2, apex: t });
        let (o, d, perp) = (V3::new(200.0, 45.0, 28.0), V3::new(0.866_025_4, 0.0, 0.5), V3::new(-0.5, 0.0, 0.866_025_4));
        let c1 = o - d * 42.0;
        let q = s.add("Q".into(), Def::Point { p: c1 });
        let qa = s.add("A".into(), Def::Point { p: c1 + perp * 11.0 });
        let qb = s.add("B".into(), Def::Point { p: c1 + V3::Y * 11.0 });
        let k3 = s.add("k₃".into(), Def::CircleCPP { c: q, a: qa, b: qb });
        let g2 = s.add("G".into(), Def::Point { p: c1 + d * 84.0 });
        let g = s.add("g".into(), Def::Segment { a: q, b: g2 });
        let cyl = s.add("Φ".into(), Def::SurfCyl { dir: k3, genr: g, bound: None });
        s.add("m".into(), Def::SurfInter { a: cone2, b: cyl, method: InterMethod::Spheres, meds: 5, step: 0 });
        for (id, col) in [(cone, [70, 150, 220]), (sph, [120, 180, 90]), (cone2, [70, 150, 220]), (cyl, [220, 140, 60])] {
            if let Some(o) = s.get_mut(id) {
                o.color = col;
            }
        }
        // вспомогательные точки и отрезки окружности цилиндра не показывать
        for id in [qa, qb, g] {
            if let Some(o) = s.get_mut(id) {
                o.visible = false;
            }
        }
        s
    }

    /// Частный случай (проецирующий цилиндр) и теорема Монжа.
    pub fn demo_mediators2() -> Scene {
        let mut s = Scene::default();
        // цилиндр ⊥ π₁ и конус с горизонтальной осью: на π₁ линия — дуга окружности
        // цилиндра, высоты точек — по параллелям конуса (профильные плоскости)
        let n = s.add("N".into(), Def::Point { p: V3::new(80.0, 45.0, 0.0) });
        let k1 = s.add("k₁".into(), Def::Circle { c: n, axis: Axis::Z, r: 14.0 });
        let g1 = s.add("G".into(), Def::Point { p: V3::new(80.0, 45.0, 60.0) });
        let g = s.add("g".into(), Def::Segment { a: n, b: g1 });
        let cyl = s.add("Φ".into(), Def::SurfCyl { dir: k1, genr: g, bound: None });
        let q = s.add("Q".into(), Def::Point { p: V3::new(40.0, 45.0, 30.0) });
        let k2 = s.add("k₂".into(), Def::Circle { c: q, axis: Axis::X, r: 25.0 });
        let t = s.add("T".into(), Def::Point { p: V3::new(130.0, 45.0, 30.0) });
        let cone = s.add("Λ".into(), Def::SurfCone { dir: k2, apex: t });
        s.add("l".into(), Def::SurfInter { a: cyl, b: cone, method: InterMethod::Projecting, meds: 3, step: 0 });
        // теорема Монжа: конус и цилиндр описаны около одной сферы
        let m = s.add("M".into(), Def::Point { p: V3::new(230.0, 45.0, 0.0) });
        let k3 = s.add("k₃".into(), Def::Circle { c: m, axis: Axis::Z, r: 30.0 });
        let sp = s.add("S".into(), Def::Point { p: V3::new(230.0, 45.0, 60.0) });
        let cone2 = s.add("Ω".into(), Def::SurfCone { dir: k3, apex: sp });
        // сфера с центром (230; 45; 25) касается конуса: r = 35·sin α, tg α = 0,5
        let r = 35.0 / 5f64.sqrt();
        let c1 = s.add("P".into(), Def::Point { p: V3::new(185.0, 45.0, 25.0) });
        let k4 = s.add("k₄".into(), Def::Circle { c: c1, axis: Axis::X, r });
        let c2 = s.add("R".into(), Def::Point { p: V3::new(275.0, 45.0, 25.0) });
        let h = s.add("h".into(), Def::Segment { a: c1, b: c2 });
        let cyl2 = s.add("Ψ".into(), Def::SurfCyl { dir: k4, genr: h, bound: None });
        s.add("m".into(), Def::SurfInter { a: cone2, b: cyl2, method: InterMethod::Spheres, meds: 2, step: 0 });
        for (id, col) in [(cyl, [220, 140, 60]), (cone, [70, 150, 220]), (cone2, [70, 150, 220]), (cyl2, [220, 140, 60])] {
            if let Some(o) = s.get_mut(id) {
                o.color = col;
            }
        }
        for id in [g, h] {
            if let Some(o) = s.get_mut(id) {
                o.visible = false;
            }
        }
        s
    }

    /// Пучок плоскостей (два наклонных конуса), эксцентрические сферы (тор и конус),
    /// способ рёбер (пирамида и призма).
    pub fn demo_mediators3() -> Scene {
        let mut s = Scene::default();
        // два наклонных конуса: плоскости через прямую S₁S₂ рассекают их по образующим
        let n1 = s.add("N".into(), Def::Point { p: V3::new(70.0, 40.0, 0.0) });
        let k1 = s.add("k₁".into(), Def::Circle { c: n1, axis: Axis::Z, r: 22.0 });
        let s1 = s.add("S".into(), Def::Point { p: V3::new(40.0, 30.0, 70.0) });
        let cone1 = s.add("Λ".into(), Def::SurfCone { dir: k1, apex: s1 });
        let n2 = s.add("K".into(), Def::Point { p: V3::new(100.0, 50.0, 0.0) });
        let k2 = s.add("k₂".into(), Def::Circle { c: n2, axis: Axis::Z, r: 20.0 });
        let s2 = s.add("T".into(), Def::Point { p: V3::new(110.0, 60.0, 40.0) });
        let cone2 = s.add("Ω".into(), Def::SurfCone { dir: k2, apex: s2 });
        s.add("l".into(), Def::SurfInter { a: cone1, b: cone2, method: InterMethod::Pencil, meds: 4, step: 0 });
        // тор (ось ⊥ π₂) и конус, ось которого — в плоскости симметрии тора
        let o = s.add("O".into(), Def::Point { p: V3::new(210.0, 45.0, 32.0) });
        let tor = s.add("Θ".into(), Def::Torus { c: o, axis: Axis::Y, big: 24.0, small: 9.0 });
        let m = s.add("M".into(), Def::Point { p: V3::new(232.0, 45.0, 0.0) });
        let k3 = s.add("k₃".into(), Def::Circle { c: m, axis: Axis::Z, r: 16.0 });
        let sp = s.add("P".into(), Def::Point { p: V3::new(232.0, 45.0, 75.0) });
        let cone3 = s.add("Δ".into(), Def::SurfCone { dir: k3, apex: sp });
        s.add("m".into(), Def::SurfInter { a: tor, b: cone3, method: InterMethod::Eccentric, meds: 3, step: 0 });
        // пирамида и горизонтальная призма (проницание): рёбра пересекают грани
        let a = s.add("A".into(), Def::Point { p: V3::new(310.0, 15.0, 0.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(375.0, 30.0, 0.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(335.0, 80.0, 0.0) });
        let apex = s.add("E".into(), Def::Point { p: V3::new(340.0, 42.0, 75.0) });
        let pyr = s.add("Π".into(), Def::Pyramid { base: vec![a, b, c], apex });
        let d = s.add("D".into(), Def::Point { p: V3::new(290.0, 32.0, 14.0) });
        let e = s.add("F".into(), Def::Point { p: V3::new(290.0, 58.0, 20.0) });
        let f = s.add("H".into(), Def::Point { p: V3::new(290.0, 42.0, 40.0) });
        let d1 = s.add("D₁".into(), Def::Point { p: V3::new(400.0, 32.0, 14.0) });
        let pr = s.add("Ψ".into(), Def::Prism { base: vec![d, e, f], top: d1 });
        s.add("n".into(), Def::SurfInter { a: pyr, b: pr, method: InterMethod::Edges, meds: 5, step: 0 });
        for (id, col) in [
            (cone1, [70, 150, 220]),
            (cone2, [220, 140, 60]),
            (tor, [120, 180, 90]),
            (cone3, [70, 150, 220]),
            (pyr, [70, 150, 220]),
            (pr, [220, 140, 60]),
        ] {
            if let Some(o) = s.get_mut(id) {
                o.color = col;
            }
        }
        s
    }

    pub fn demo_loft() -> Scene {
        let mut s = Scene::default();
        // по сечениям: окружность, эллипс (дугами не задать — окружность через 3 точки), окружность
        let mut sects = Vec::new();
        for (i, (x, z, r)) in [(130.0, 0.0, 16.0), (125.0, 25.0, 26.0), (132.0, 55.0, 12.0)].iter().enumerate() {
            let c = s.add(format!("O{}", crate::names::subscript(i as u8 + 1)), Def::Point { p: V3::new(*x, 45.0, *z) });
            sects.push(s.add(format!("k{}", crate::names::subscript(i as u8 + 1)), Def::Circle { c, axis: Axis::Z, r: *r }));
        }
        let lf = s.add("Φ".into(), Def::SurfLoft { sects });
        // кинематическая: сечение — дуга ABC, направляющие из A и C
        let a = s.add("A".into(), Def::Point { p: V3::new(85.0, 20.0, 5.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(70.0, 35.0, 5.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(55.0, 20.0, 5.0) });
        let arc = s.add("m".into(), Def::Arc3P { a, b, c });
        let a1 = s.add("D".into(), Def::Point { p: V3::new(90.0, 75.0, 45.0) });
        let a2 = s.add("E".into(), Def::Point { p: V3::new(92.0, 45.0, 25.0) });
        let ga = s.add("g".into(), Def::Bezier { pts: vec![a, a2, a1] });
        let c1 = s.add("F".into(), Def::Point { p: V3::new(45.0, 70.0, 40.0) });
        let gc = s.add("h".into(), Def::Segment { a: c, b: c1 });
        let sw = s.add("Ψ".into(), Def::SurfSweep { sect: arc, guides: vec![ga, gc] });
        // эллипсоид
        let e = s.add("Q".into(), Def::Point { p: V3::new(25.0, 40.0, 35.0) });
        let el = s.add("Λ".into(), Def::Ellipsoid { c: e, rx: 15.0, ry: 22.0, rz: 12.0 });
        for (id, col) in [(lf, [70, 150, 220]), (sw, [220, 140, 60]), (el, [120, 180, 90])] {
            if let Some(o) = s.get_mut(id) {
                o.color = col;
            }
        }
        s
    }

    /// Пример с поверхностями: наклонный цилиндр, ограниченный плоскостью
    /// общего положения, конус и сфера.
    pub fn demo_surfaces() -> Scene {
        let mut s = Scene::default();
        let o1 = s.add("M".into(), Def::Point { p: V3::new(105.0, 40.0, 0.0) });
        let k1 = s.add("k₁".into(), Def::Circle { c: o1, axis: Axis::Z, r: 18.0 });
        let g1 = s.add("G".into(), Def::Point { p: V3::new(130.0, 20.0, 5.0) });
        let g2 = s.add("H".into(), Def::Point { p: V3::new(115.0, 30.0, 50.0) });
        let g = s.add("g".into(), Def::Segment { a: g1, b: g2 });
        let a = s.add("A".into(), Def::Point { p: V3::new(140.0, 10.0, 60.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(70.0, 20.0, 40.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(110.0, 80.0, 45.0) });
        let pl = s.add("β".into(), Def::Plane3P { a, b, c });
        if let Some(o) = s.get_mut(pl) {
            o.color = [150, 150, 160];
        }
        s.add("Φ".into(), Def::SurfCyl { dir: k1, genr: g, bound: Some(pl) });
        let o2 = s.add("N".into(), Def::Point { p: V3::new(45.0, 40.0, 0.0) });
        let k2 = s.add("k₂".into(), Def::Circle { c: o2, axis: Axis::Z, r: 20.0 });
        let sp = s.add("S".into(), Def::Point { p: V3::new(40.0, 35.0, 60.0) });
        s.add("Λ".into(), Def::SurfCone { dir: k2, apex: sp });
        let o3 = s.add("P".into(), Def::Point { p: V3::new(-5.0, 35.0, 25.0) });
        s.add("Σ".into(), Def::Sphere { c: o3, r: 20.0 });
        s
    }
}

impl Scene {
    /// Пример способа замены плоскостей проекций: новая плоскость π₄ ⊥ π₁,
    /// параллельная отрезку AB, — на неё AB проецируется в натуральную величину.
    /// Перпендикуляр к плоскости, главные линии плоскости, линия ската, плоскость
    /// по следам, касательная плоскость к сфере.
    pub fn demo_lines() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(110.0, 10.0, 10.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(60.0, 55.0, 55.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(20.0, 20.0, 25.0) });
        for (p, q) in [(a, b), (b, c), (c, a)] {
            s.add(String::new(), Def::Segment { a: p, b: q });
        }
        let pl = s.add("α".into(), Def::Plane3P { a, b, c });
        let d = s.add("D".into(), Def::Point { p: V3::new(75.0, 10.0, 60.0) });
        let k = s.add("K".into(), Def::PointFoot { p: d, to: pl });
        s.add("DK".into(), Def::Segment { a: d, b: k });
        // через средние по высоте и глубине вершины — внутри треугольника
        s.add("h".into(), Def::PlaneLine { plane: pl, p: c, kind: PlaneLineKind::H });
        s.add("f".into(), Def::PlaneLine { plane: pl, p: c, kind: PlaneLineKind::F });
        s.add("s".into(), Def::PlaneLine { plane: pl, p: b, kind: PlaneLineKind::SlopeH });
        s.add("β".into(), Def::PlaneTraces { x: -15.0, ah: 145.0, af: 130.0 });
        let o = s.add("O".into(), Def::Point { p: V3::new(-110.0, 35.0, 35.0) });
        let sph = s.add("Φ".into(), Def::Sphere { c: o, r: 25.0 });
        let m = s.add("M".into(), Def::PointSurf { surf: sph, proj: Proj::V, uv: (-98.0, 48.0), back: false });
        s.add("τ".into(), Def::PlaneTangent { surf: sph, p: m });
        s.add("n".into(), Def::LineNormal { surf: sph, p: m });
        s.about = "Перпендикуляр DK к плоскости α(ABC) и его основание K; горизонталь h, фронталь f и линия \
                   ската s плоскости α; плоскость β, заданная следами; касательная плоскость τ и нормаль n \
                   к сфере Φ в точке M."
            .into();
        s
    }

    /// Плоскопараллельное перемещение: треугольник ABC перемещается ∥ π₁ так, что его
    /// горизонталь CK станет ⊥ оси x (плоскость — фронтально-проецирующая), затем ∥ π₂ —
    /// до положения ∥ π₁: горизонтальная проекция A₂B₂C₂ — натуральная величина.
    pub fn demo_move() -> Scene {
        let mut s = Scene::default();
        let (pa, pb, pc) = (V3::new(85.0, 10.0, 10.0), V3::new(45.0, 50.0, 50.0), V3::new(20.0, 15.0, 30.0));
        let a = s.add("A".into(), Def::Point { p: pa });
        let b = s.add("B".into(), Def::Point { p: pb });
        let c = s.add("C".into(), Def::Point { p: pc });
        // K на AB на высоте C: CK — горизонталь
        let t = (pc.z - pa.z) / (pb.z - pa.z);
        let pk = pa + (pb - pa) * t;
        let k = s.add("K".into(), Def::Point { p: pk });
        let segs: Vec<(Id, Id)> = vec![(a, b), (b, c), (c, a), (c, k)];
        let names = ["AB", "BC", "CA", "CK"];
        for ((p, q), n) in segs.iter().zip(names) {
            s.add(n.into(), Def::Segment { a: *p, b: *q });
        }
        let fh = Frame::main(Proj::H);
        // из двух поворотов на ±90° от «∥ оси» — тот, при котором фигура ближе к π₂ не уходит
        // за неё; сдвиг — чтобы ближайшая точка была на y = 10
        let al = align_angle(&fh, pc, pk).unwrap_or(0.0);
        let min_y = |ang: f64| [pa, pb, pc].iter().map(|p| move_point(&fh, pa, *p, ang, (0.0, 0.0)).y).fold(f64::INFINITY, f64::min);
        let ang1 = if min_y(al + 90.0) >= min_y(al - 90.0) { al + 90.0 } else { al - 90.0 };
        let plane = RotPlane::Main(Proj::H);
        let sh1 = (130.0, 10.0 - min_y(ang1));
        let mut m1 = HashMap::new();
        for (p, n) in [(a, "A₁"), (b, "B₁"), (c, "C₁"), (k, "K₁")] {
            m1.insert(p, s.add(n.into(), Def::PointMove { p, c: a, plane, angle: ang1, shift: sh1 }));
        }
        for ((p, q), n) in segs.iter().zip(["A₁B₁", "B₁C₁", "C₁A₁", "C₁K₁"]) {
            s.add(n.into(), Def::Segment { a: m1[p], b: m1[q] });
        }
        // второе перемещение ∥ π₂: фронтальная проекция (прямая) — ∥ оси x
        let g = s.evaluate();
        let fv = Frame::main(Proj::V);
        let (a1, b1) = (g[&m1[&a]].as_point().unwrap_or(pa), g[&m1[&b]].as_point().unwrap_or(pb));
        let ang2 = align_angle(&fv, a1, b1).unwrap_or(0.0);
        let plane2 = RotPlane::Main(Proj::V);
        let sh2 = (85.0, -10.0);
        let mut m2 = HashMap::new();
        for (p, n) in [(a, "A₂"), (b, "B₂"), (c, "C₂")] {
            m2.insert(p, s.add(n.into(), Def::PointMove { p: m1[&p], c: m1[&a], plane: plane2, angle: ang2, shift: sh2 }));
        }
        for ((p, q), n) in segs[..3].iter().zip(["A₂B₂", "B₂C₂", "C₂A₂"]) {
            s.add(n.into(), Def::Segment { a: m2[p], b: m2[q] });
        }
        // оформление: размер натуральной величины стороны и надпись с выноской
        let on = |id: Id| EpPt::On(id, RotPlane::Main(Proj::H));
        let gray = [128, 128, 128];
        let d = s.add("р1".into(), Def::Dim { a: on(m2[&a]), b: on(m2[&b]), off: -12.0, text: String::new() });
        let nt = s.add(
            "н1".into(),
            Def::Note {
                at: EpPt::Fixed([-95.0, 105.0]), text: "Натуральная величина ΔABC".into(), leader: Some(on(m2[&c]))
            },
        );
        for id in [d, nt] {
            if let Some(o) = s.get_mut(id) {
                o.color = gray;
            }
        }
        s.about = "Способ плоскопараллельного перемещения. 1) ΔABC перемещается ∥ π₁: горизонтальная проекция \
                   сохраняет форму, горизонталь C₁′K₁′ ⊥ x — плоскость становится фронтально-проецирующей \
                   (A₁″B₁″C₁″ — прямая); на π₂ точки движутся по прямым ∥ x. 2) Перемещение ∥ π₂ до положения \
                   A₂″B₂″ ∥ x — плоскость горизонтальная, A₂′B₂′C₂′ — натуральная величина треугольника. \
                   Перетащите A₁′ или A₂″, чтобы сдвинуть фигуру."
            .into();
        s
    }

    pub fn demo_aux() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(80.0, 15.0, 10.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 45.0, 50.0) });
        s.add("AB".into(), Def::Segment { a, b });
        let c = s.add("C".into(), Def::Point { p: V3::new(60.0, 50.0, 25.0) });
        let _ = c;
        // ось x₁₄ ∥ A′B′ — на π₄ отрезок AB в натуральную величину
        let pts = [V3::new(80.0, 15.0, 10.0), V3::new(30.0, 45.0, 50.0), V3::new(60.0, 50.0, 25.0)];
        let (p, q) = ((84.0, 22.0), (34.0, 52.0));
        let side = Frame::main(Proj::H).auto_side(p, q, &pts);
        let p4 = s.add("π₄".into(), Def::AuxProj { base: Proj::H, parent: None, p: [p.0, p.1], q: [q.0, q.1], side, align: None });
        // ось x₄₅ ⊥ AᴵⱽBᴵⱽ — на π₅ отрезок AB проецируется в точку
        let g = s.evaluate();
        if let Some(Geo::Aux(ag)) = g.get(&p4) {
            let f = ag.frame;
            let (a4, b4) = (f.st(V3::new(80.0, 15.0, 10.0)), f.st(V3::new(30.0, 45.0, 50.0)));
            let l = (b4.0 - a4.0).hypot(b4.1 - a4.1);
            let w = ((b4.0 - a4.0) / l, (b4.1 - a4.1) / l);
            let p = (b4.0 + w.0 * 12.0, b4.1 + w.1 * 12.0);
            let q = (p.0 - w.1 * 40.0, p.1 + w.0 * 40.0);
            let pts: Vec<V3> = g.values().filter_map(|x| x.as_point()).collect();
            let side = f.auto_side(p, q, &pts);
            s.add("π₅".into(), Def::AuxProj { base: Proj::H, parent: Some(p4), p: [p.0, p.1], q: [q.0, q.1], side, align: None });
        }
        s
    }
}

pub fn axis_vec(a: Axis) -> V3 {
    match a {
        Axis::X => V3::X,
        Axis::Y => V3::Y,
        Axis::Z => V3::Z,
    }
}

pub fn fmt(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 1e-9 { format!("{}", r.round() as i64) } else { format!("{r}") }
}

fn eval_def(def: &Def, g: &HashMap<Id, Geo>, scene: &Scene, tol: f64) -> Geo {
    use Geo::Invalid;
    let name = |id: Id| scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
    let point = |id: Id| -> Result<V3, Geo> {
        g.get(&id).and_then(|x| x.as_point()).ok_or_else(|| Invalid(format!("точка {} не определена", name(id))))
    };
    let line = |id: Id| -> Result<Line3, Geo> {
        g.get(&id)
            .and_then(|x| x.as_line())
            .filter(|l| l.d.len() > EPS)
            .ok_or_else(|| Invalid(format!("прямая {} не определена", name(id))))
    };
    let path = |id: Id| -> Result<(Vec<V3>, bool), Geo> {
        g.get(&id).and_then(|x| x.as_path()).ok_or_else(|| Invalid(format!("линия {} не определена (нужен отрезок или кривая)", name(id))))
    };
    let plane = |id: Id| -> Result<Plane3, Geo> {
        g.get(&id).and_then(|x| x.as_plane()).ok_or_else(|| Invalid(format!("плоскость {} не определена", name(id))))
    };

    let surf = |id: Id| -> Result<Vec<crate::sections::Tri>, Geo> {
        g.get(&id).and_then(crate::sections::solid_tris).ok_or_else(|| Invalid(format!("поверхность {} не определена", name(id))))
    };

    let r: Result<Geo, Geo> = (|| {
        Ok(match *def {
            Def::Pyramid { ref base, apex } | Def::Prism { ref base, top: apex } => {
                if base.len() < 3 {
                    return Err(Invalid("в основании нужно хотя бы три точки".into()));
                }
                let b: Vec<V3> = base.iter().map(|i| point(*i)).collect::<Result<_, _>>()?;
                let a = point(apex)?;
                let Some(pl) = Plane3::from_points(b[0], b[1], b[2]) else {
                    return Err(Invalid("точки основания на одной прямой".into()));
                };
                if b.iter().any(|p| pl.signed_dist(*p).abs() > 1e-6 * (1.0 + p.len())) {
                    return Err(Invalid("точки основания не лежат в одной плоскости".into()));
                }
                let pyr = matches!(def, Def::Pyramid { .. });
                let h = if pyr { pl.signed_dist(a) } else { (a - b[0]).dot(pl.n) };
                if h.abs() < 1e-9 {
                    return Err(Invalid(if pyr {
                        "вершина лежит в плоскости основания".into()
                    } else {
                        "боковое ребро лежит в плоскости основания".into()
                    }));
                }
                Geo::Poly(Box::new(if pyr { sf::pyramid(&b, a) } else { sf::prism(&b, a) }))
            }
            Def::Unfold { solid, at } => {
                let strip = match (g.get(&solid), scene.get(solid).map(|o| &o.def)) {
                    (Some(Geo::Poly(pg)), Some(d)) => {
                        let nm = |i: Id| name(i);
                        let names = match d {
                            Def::Pyramid { base, apex } => Some((base.iter().map(|i| nm(*i)).collect(), vec![nm(*apex); base.len()])),
                            Def::Prism { base, top } => Some((
                                base.iter().map(|i| nm(*i)).collect(),
                                base.iter().enumerate().map(|(k, i)| if k == 0 { nm(*top) } else { format!("{}₁", nm(*i)) }).collect(),
                            )),
                            _ => None,
                        };
                        crate::unfold::Strip {
                            bot: pg.bot.iter().map(|i| pg.verts[*i]).collect(),
                            top: pg.top.iter().map(|i| pg.verts[*i]).collect(),
                            closed: true,
                            cap_bot: true,
                            cap_top: pg.prism,
                            folds: true,
                            names: names.map(|(b, t): (Vec<String>, Vec<String>)| {
                                (b.into_iter().map(|x| x + "⁰").collect(), t.into_iter().map(|x| x + "⁰").collect())
                            }),
                        }
                    }
                    (Some(Geo::Surface(sg)), Some(Def::SurfCyl { .. } | Def::SurfCone { .. })) => {
                        let nv = sg.nv();
                        let bot: Vec<V3> = sg.grid.iter().map(|c| c[0]).collect();
                        let top: Vec<V3> = sg.grid.iter().map(|c| c[nv - 1]).collect();
                        let planar = |r: &[V3]| {
                            let n = r.len();
                            let c = r.iter().fold(V3::ZERO, |s, p| s + *p) / n as f64;
                            let nrm = (0..n).fold(V3::ZERO, |s, k| s + (r[k] - c).cross(r[(k + 1) % n] - c));
                            let Some(pl) = Plane3::from_point_normal(c, nrm) else { return false };
                            r.iter().all(|p| pl.signed_dist(*p).abs() < 1e-6 * (1.0 + p.len()))
                        };
                        let degenerate = |r: &[V3]| r.iter().all(|p| (*p - r[0]).len() < 1e-9);
                        crate::unfold::Strip {
                            cap_bot: sg.closed_u && !degenerate(&bot) && planar(&bot),
                            cap_top: sg.closed_u && !degenerate(&top) && planar(&top),
                            bot,
                            top,
                            closed: sg.closed_u,
                            folds: false,
                            names: None,
                        }
                    }
                    (Some(Geo::Surface(_)), _) => {
                        return Err(Invalid("развёртываются многогранники, цилиндр и конус".into()));
                    }
                    _ => return Err(Invalid(format!("тело {} не определено", name(solid)))),
                };
                match crate::unfold::unfold(&strip) {
                    Ok(mut sh) => {
                        sh.shift((at[0], at[1]));
                        Geo::Sheet(Box::new(sh))
                    }
                    Err(e) => Invalid(e),
                }
            }
            Def::SurfSection { surf: s, plane: p } => {
                let r = crate::sections::slice(&surf(s)?, plane(p)?);
                if r.is_empty() {
                    return Err(Invalid("плоскость не пересекает поверхность".into()));
                }
                Geo::Curves(r)
            }
            Def::SurfInter { a, b, .. } => {
                let r = crate::sections::mesh_mesh(&surf(a)?, &surf(b)?);
                if r.is_empty() {
                    return Err(Invalid("поверхности не пересекаются".into()));
                }
                Geo::Curves(r)
            }
            Def::PointLS { line: l, surf: s, index } => {
                let (p, d, seg) = match g.get(&l) {
                    Some(Geo::Segment(a, b)) => (*a, *b - *a, true),
                    _ => {
                        let ln = line(l)?;
                        (ln.p, ln.d, false)
                    }
                };
                let mut ts = crate::sections::line_hits(&surf(s)?, p, d);
                if seg {
                    ts.retain(|t| (-1e-9..=1.0 + 1e-9).contains(t));
                }
                match ts.get(index) {
                    Some(t) => Geo::Point(p + d * *t),
                    None if ts.is_empty() => Invalid(format!("{} не пересекает {}", name(l), name(s))),
                    None => Invalid(format!("точек пересечения только {}", ts.len())),
                }
            }
            Def::PointSurf { surf: s, proj, uv, back } => {
                let f = Frame::main(proj);
                let p0 = f.o3 + f.eu * uv.0 + f.ev * uv.1;
                let ts = crate::sections::line_hits(&surf(s)?, p0, f.n);
                // ближняя к наблюдателю — с наибольшей глубиной
                match if back { ts.first() } else { ts.last() } {
                    Some(t) => Geo::Point(p0 + f.n * *t),
                    None => Invalid(format!("проекция точки вне проекции поверхности {}", name(s))),
                }
            }
            Def::SectionTrue { sect, onto, flip } => {
                let parts = g.get(&sect).and_then(|x| x.parts()).ok_or_else(|| Invalid(format!("сечение {} не определено", name(sect))))?;
                let pl = match scene.get(sect).map(|o| &o.def) {
                    Some(Def::SurfSection { plane: p, .. }) => plane(*p)?,
                    _ => return Err(Invalid(format!("{} — не сечение плоскостью", name(sect)))),
                };
                let f = Frame::main(onto);
                let rot: Box<dyn Fn(V3) -> V3> = match align_axis(pl, onto, 0.0, flip) {
                    Ok((axis, ang)) => Box::new(move |p| sf::rotate(p, axis, ang)),
                    // плоскость уровня — сечение уже в натуральную величину
                    Err(_) => Box::new(|p| p),
                };
                let mut segs = Vec::new();
                for (pts, closed) in parts {
                    let q: Vec<(f64, f64)> = pts.iter().map(|p| f.epure_of(rot(*p))).collect();
                    segs.extend(q.windows(2).map(|w| (w[0], w[1])));
                    if closed && q.len() > 2 {
                        segs.push((q[q.len() - 1], q[0]));
                    }
                }
                Geo::Flat(segs, false)
            }
            Def::Point { p } => Geo::Point(p),
            Def::PointRot { p, c, plane, angle } => {
                let f = plane.frame(g).ok_or_else(|| Invalid("плоскость вращения не определена".into()))?;
                Geo::Point(rotate_point(&f, point(c)?, point(p)?, angle))
            }
            Def::PointMove { p, c, plane, angle, shift } => {
                let f = plane.frame(g).ok_or_else(|| Invalid("плоскость перемещения не определена".into()))?;
                Geo::Point(move_point(&f, point(c)?, point(p)?, angle, shift))
            }
            Def::TrueLen { seg, field, flip } => {
                let (a, b) = match g.get(&seg) {
                    Some(Geo::Segment(a, b)) => (*a, *b),
                    _ => return Err(Invalid(format!("{} — не отрезок", name(seg)))),
                };
                let f = field.frame(g).ok_or_else(|| Invalid("плоскость проекций не определена".into()))?;
                let t = true_len_tri(&f, a, b, flip);
                Geo::Flat(vec![(t.a, t.b), (t.b, t.t), (t.a, t.t)], false)
            }
            Def::Dim { a, b, .. } => {
                let (Some(pa), Some(pb)) = (a.resolve(g), b.resolve(g)) else {
                    return Err(Invalid("конец размера не определён".into()));
                };
                if (pa.0 - pb.0).hypot(pa.1 - pb.1) < 1e-9 {
                    return Err(Invalid("концы размера совпадают".into()));
                }
                // размер рисуется на эпюре по определению (см. view2d)
                Geo::Flat(Vec::new(), false)
            }
            Def::Note { at, leader, .. } => {
                if at.resolve(g).is_none() || leader.is_some_and(|l| l.resolve(g).is_none()) {
                    return Err(Invalid("место надписи не определено".into()));
                }
                Geo::Flat(Vec::new(), false)
            }
            Def::EpLine { a, b, dashed, ext } => {
                let (Some(pa), Some(pb)) = (a.resolve(g), b.resolve(g)) else {
                    return Err(Invalid("конец линии не определён".into()));
                };
                let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
                let l = dx.hypot(dy);
                if ext && l > 1e-9 {
                    let k = 5000.0 / l;
                    Geo::Flat(vec![((pa.0 - dx * k, pa.1 - dy * k), (pb.0 + dx * k, pb.1 + dy * k))], dashed)
                } else {
                    Geo::Flat(vec![(pa, pb)], dashed)
                }
            }
            Def::PointAlign { p, plane: pl, onto, level, flip, frac, back } => {
                let h = match level {
                    Some(k) => point(k)?.dot(proj_normal(onto)),
                    None => 0.0,
                };
                match align_axis(plane(pl)?, onto, h, flip) {
                    Ok((axis, ang)) => {
                        let a = if back { -ang } else { ang } * frac;
                        Geo::Point(sf::rotate(point(p)?, axis, a))
                    }
                    Err(e) => Invalid(e),
                }
            }
            Def::PointLL { a, b } => match intersect_lines(line(a)?, line(b)?, tol.max(1e-6)) {
                LineLineResult::Point(p) => Geo::Point(p),
                LineLineResult::Parallel => Invalid("прямые параллельны".into()),
                LineLineResult::Skew(d) => Invalid(format!("прямые скрещиваются (расстояние {})", fmt(d))),
            },
            Def::PointLP { line: l, plane: p } => match intersect_line_plane(line(l)?, plane(p)?) {
                Some(x) => Geo::Point(x),
                None => Invalid("прямая параллельна плоскости".into()),
            },
            Def::Segment { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                if (a - b).len() < EPS { Invalid("точки совпадают".into()) } else { Geo::Segment(a, b) }
            }
            Def::Line { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                if (a - b).len() < EPS {
                    Invalid("точки совпадают".into())
                } else {
                    Geo::Line(Line3 { p: a, d: (b - a).normalized() })
                }
            }
            Def::LinePP { a, b } => match intersect_planes(plane(a)?, plane(b)?) {
                Some(l) => Geo::Line(l),
                None => Invalid("плоскости параллельны".into()),
            },
            Def::Plane3P { a, b, c } => {
                let (a, b, c) = (point(a)?, point(b)?, point(c)?);
                match Plane3::from_points(a, b, c) {
                    Some(p) => Geo::Plane(p, vec![a, b, c]),
                    None => Invalid("точки лежат на одной прямой".into()),
                }
            }
            Def::PlanePL { p, line: l } => {
                let (p, l) = (point(p)?, line(l)?);
                match Plane3::from_point_normal(p, (p - l.p).cross(l.d)) {
                    Some(pl) => Geo::Plane(pl, vec![]),
                    None => Invalid("точка лежит на прямой".into()),
                }
            }
            Def::PlaneLL { a, b } => {
                let (la, lb) = (line(a)?, line(b)?);
                let n = la.d.cross(lb.d);
                if n.len() < EPS * la.d.len() * lb.d.len() {
                    // параллельные прямые
                    match Plane3::from_point_normal(la.p, (lb.p - la.p).cross(la.d)) {
                        Some(pl) => Geo::Plane(pl, vec![]),
                        None => Invalid("прямые совпадают".into()),
                    }
                } else {
                    let pl = Plane3::from_point_normal(la.p, n).unwrap();
                    let d = pl.signed_dist(lb.p).abs();
                    if d > tol.max(1e-6) {
                        Invalid(format!("прямые скрещиваются (расстояние {})", fmt(d)))
                    } else {
                        Geo::Plane(pl, vec![])
                    }
                }
            }
            Def::PlaneLevel { axis, value } => {
                let n = match axis {
                    Axis::X => V3::X,
                    Axis::Y => V3::Y,
                    Axis::Z => V3::Z,
                };
                Geo::Plane(Plane3 { n, d: value }, vec![])
            }
            Def::PlaneProj { kind, line: l } => {
                let l = line(l)?;
                match Plane3::from_point_normal(l.p, l.d.cross(kind.dir())) {
                    Some(p) => Geo::Plane(p, vec![]),
                    None => Invalid("прямая сама является проецирующей".into()),
                }
            }
            Def::PlanePerp { p, line: l } => {
                let (p, l) = (point(p)?, line(l)?);
                Geo::Plane(Plane3::from_point_normal(p, l.d).unwrap(), vec![])
            }
            Def::PlanePar { p, plane: pl } => {
                let (p, pl) = (point(p)?, plane(pl)?);
                Geo::Plane(Plane3::from_point_normal(p, pl.n).unwrap(), vec![])
            }
            Def::PlaneTraces { x, ah, af } => match traces_plane(x, ah, af) {
                Some(pl) => Geo::Plane(pl, vec![]),
                None => Invalid("следы совпадают с осью x — плоскость не задана".into()),
            },
            Def::PlaneTangent { surf: s, p } => {
                let p = point(p)?;
                let n = surface_normal(scene, g, s, p).map_err(Invalid)?;
                let pl = Plane3::from_point_normal(p, n).unwrap();
                // квадрат вокруг точки касания — фигура плоскости
                let size = g.get(&s).and_then(geo_extent).unwrap_or(40.0) * 0.3;
                let u = n.any_perp().normalized();
                let v = n.normalized().cross(u);
                let pts = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(a, b)| p + u * (a * size) + v * (b * size));
                Geo::Plane(pl, pts.to_vec())
            }
            Def::LineNormal { surf: s, p } => {
                let p = point(p)?;
                let n = surface_normal(scene, g, s, p).map_err(Invalid)?;
                Geo::Line(Line3 { p, d: n.normalized() })
            }
            Def::PointFoot { p, to } => {
                let p = point(p)?;
                match g.get(&to) {
                    Some(x) if x.as_plane().is_some() => {
                        let pl = x.as_plane().unwrap();
                        Geo::Point(p - pl.n * pl.signed_dist(p))
                    }
                    _ => {
                        let l = line(to)?;
                        let d = l.d.normalized();
                        Geo::Point(l.p + d * d.dot(p - l.p))
                    }
                }
            }
            Def::LinePerp { p, to } => {
                let p = point(p)?;
                match g.get(&to) {
                    Some(x) if x.as_plane().is_some() => Geo::Line(Line3 { p, d: x.as_plane().unwrap().n }),
                    _ => {
                        let l = line(to)?;
                        let d = l.d.normalized();
                        let foot = l.p + d * d.dot(p - l.p);
                        if (foot - p).len() < tol.max(1e-6) {
                            return Err(Invalid(
                                "точка лежит на прямой — перпендикуляров через неё много; задайте плоскость ⊥ прямой".into(),
                            ));
                        }
                        Geo::Line(Line3 { p, d: (foot - p).normalized() })
                    }
                }
            }
            Def::LinePar { p, line: l } => {
                let (p, l) = (point(p)?, line(l)?);
                Geo::Line(Line3 { p, d: l.d.normalized() })
            }
            Def::PlaneLine { plane: pl, p, kind } => {
                let (fig, pl) = match g.get(&pl) {
                    Some(Geo::Plane(x, pts)) => (pts.clone(), *x),
                    _ => (vec![], plane(pl)?),
                };
                let p = point(p)?;
                let l = plane_line(pl, p, kind).map_err(Invalid)?;
                match clip_to_polygon(l, &fig) {
                    Some((a, b)) if (a - b).len() > tol.max(1e-6) => Geo::Segment(a, b),
                    _ => Geo::Line(l),
                }
            }
            Def::Circle { c, axis, r } => {
                if r <= 0.0 {
                    return Err(Invalid("радиус должен быть положительным".into()));
                }
                Geo::Curve(sf::circle(point(c)?, axis_vec(axis), r, 96), true)
            }
            Def::CircleCPP { c, a, b } => {
                let (pc, pa, pb) = (point(c)?, point(a)?, point(b)?);
                let (u, nrm) = ((pa - pc), (pa - pc).cross(pb - pc));
                if u.len() < 1e-9 {
                    return Err(Invalid("точка совпадает с центром".into()));
                }
                if nrm.len() < 1e-9 * u.len() * (pb - pc).len().max(1e-9) {
                    return Err(Invalid("три точки на одной прямой — плоскость не задана".into()));
                }
                Geo::Curve(sf::arc(pc, pa, nrm, std::f64::consts::TAU, 96, true), true)
            }
            Def::Arc3P { a, b, c } => {
                let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
                match sf::circumcircle(pa, pb, pc) {
                    Some((o, nrm, _)) => {
                        // угол от A до C против часовой стрелки вокруг нормали (A→B→C)
                        let ang = sf::angle_around(o, pa, pc, nrm);
                        Geo::Curve(sf::arc(o, pa, nrm, ang, 64, false), false)
                    }
                    None => Invalid("точки лежат на одной прямой".into()),
                }
            }
            Def::ArcC { c, a, b, big } => {
                let (pc, pa, pb) = (point(c)?, point(a)?, point(b)?);
                let nrm = (pa - pc).cross(pb - pc);
                if (pa - pc).len() < 1e-9 || nrm.len() < 1e-9 * (pa - pc).len() * (pb - pc).len().max(1e-9) {
                    return Err(Invalid("центр и точки на одной прямой — плоскость дуги не задана".into()));
                }
                let ang = sf::angle_around(pc, pa, pb, nrm);
                let ang = if big { ang - std::f64::consts::TAU } else { ang };
                Geo::Curve(sf::arc(pc, pa, nrm, ang, 64, false), false)
            }
            Def::Circle3P { a, b, c } => match sf::circle_3p(point(a)?, point(b)?, point(c)?, 96) {
                Some(p) => Geo::Curve(p, true),
                None => Invalid("точки лежат на одной прямой".into()),
            },
            Def::Spline { ref pts, closed } => {
                let p: Vec<V3> = pts.iter().map(|id| point(*id)).collect::<Result<_, _>>()?;
                if p.len() < 2 || (closed && p.len() < 3) {
                    return Err(Invalid("мало точек".into()));
                }
                Geo::Curve(sf::spline(&p, closed, 16), closed)
            }
            Def::Bezier { ref pts } => {
                let p: Vec<V3> = pts.iter().map(|id| point(*id)).collect::<Result<_, _>>()?;
                if p.len() < 2 {
                    return Err(Invalid("мало точек".into()));
                }
                Geo::Curve(sf::bezier(&p, (24 * (p.len() - 1)).clamp(48, 400)), false)
            }
            Def::CurveEq { ref x, ref y, ref z, t0, t1, origin } => {
                let o = match origin {
                    Some(o) => point(o)?,
                    None => V3::ZERO,
                };
                match eval_curve_eq([x, y, z], t0, t1, CURVE_EQ_SAMPLES) {
                    Ok((pts, closed)) => Geo::Curve(pts.into_iter().map(|p| p + o).collect(), closed),
                    Err(e) => Invalid(e),
                }
            }
            Def::SurfCyl { dir, genr, bound } => {
                let (d, closed) = path(dir)?;
                let d = sf::resample(&d, closed, sf::NU);
                let v = match g.get(&genr) {
                    Some(Geo::Segment(a, b)) => *b - *a,
                    Some(Geo::Line(l)) if bound.is_some() => l.d,
                    _ => return Err(Invalid("образующая — отрезок (или прямая при ограничивающей плоскости)".into())),
                };
                match bound {
                    Some(b) => match sf::cylinder_to_plane(&d, closed, v, plane(b)?) {
                        Some(s) => Geo::Surface(Box::new(s)),
                        None => Invalid("образующая параллельна ограничивающей плоскости".into()),
                    },
                    None => Geo::Surface(Box::new(sf::cylinder(&d, closed, v))),
                }
            }
            Def::SurfCone { dir, apex } => {
                let (d, closed) = path(dir)?;
                let d = sf::resample(&d, closed, sf::NU);
                Geo::Surface(Box::new(sf::cone(&d, closed, point(apex)?)))
            }
            Def::SurfRuled { a, b } => {
                let (pa, ca) = path(a)?;
                let (pb, cb) = path(b)?;
                let closed = ca && cb;
                let pa = sf::resample(&pa, closed, sf::NU);
                let pb = sf::resample(&pb, closed, sf::NU);
                Geo::Surface(Box::new(sf::ruled(&pa, &pb, closed)))
            }
            Def::SurfRev { axis, genr } => {
                let ax = line(axis)?;
                let (p, closed) = path(genr)?;
                let is_seg = matches!(g.get(&genr), Some(Geo::Segment(..)));
                let mut p = sf::resample(&p, closed, sf::NV * 2);
                if closed {
                    p.push(p[0]);
                }
                Geo::Surface(Box::new(sf::revolution(&p, ax, is_seg)))
            }
            Def::Sphere { c, r } => {
                if r <= 0.0 {
                    return Err(Invalid("радиус должен быть положительным".into()));
                }
                Geo::Surface(Box::new(sf::sphere(point(c)?, r)))
            }
            Def::SphereCP { c, p } => {
                let (pc, pp) = (point(c)?, point(p)?);
                let r = (pp - pc).len();
                if r < 1e-9 {
                    return Err(Invalid("точка совпадает с центром".into()));
                }
                Geo::Surface(Box::new(sf::sphere(pc, r)))
            }
            Def::Ellipsoid { c, rx, ry, rz } => {
                if rx <= 0.0 || ry <= 0.0 || rz <= 0.0 {
                    return Err(Invalid("полуоси должны быть положительными".into()));
                }
                Geo::Surface(Box::new(sf::ellipsoid(point(c)?, V3::new(rx, ry, rz))))
            }
            Def::SurfLoft { ref sects } => {
                if sects.len() < 2 {
                    return Err(Invalid("нужно хотя бы два сечения".into()));
                }
                let ps: Vec<(Vec<V3>, bool)> = sects.iter().map(|id| path(*id)).collect::<Result<_, _>>()?;
                match sf::loft(&ps) {
                    Ok(sg) => Geo::Surface(Box::new(sg)),
                    Err(e) => Invalid(e),
                }
            }
            Def::SurfSweep { sect, ref guides } => {
                if guides.is_empty() {
                    return Err(Invalid("нужна хотя бы одна направляющая".into()));
                }
                let s0 = path(sect)?;
                let gs: Vec<(Vec<V3>, bool)> = guides.iter().map(|id| path(*id)).collect::<Result<_, _>>()?;
                Geo::Surface(Box::new(sf::sweep(&s0, &gs)))
            }
            Def::Torus { c, axis, big, small } => {
                if big <= 0.0 || small <= 0.0 {
                    return Err(Invalid("радиусы должны быть положительными".into()));
                }
                Geo::Surface(Box::new(sf::torus(point(c)?, axis_vec(axis), big, small)))
            }
            Def::AuxProj { base, parent, p, mut q, side, align } => {
                let base_frame = match parent {
                    None => Frame::main(base),
                    Some(pid) => match g.get(&pid) {
                        Some(Geo::Aux(pa)) => pa.frame,
                        _ => {
                            return Err(Invalid(format!("базовая плоскость {} не определена", name(pid))));
                        }
                    },
                };
                // ось, ограниченная прямой: направление — по проекции прямой на базовую плоскость
                // направление вырожденной проекции (проецирующая прямая, совпавшие
                // проекции точек) не определено — тогда ось остаётся в последнем положении
                if let Some(al) = align
                    && let Some((mut du, mut dv)) = align_dir(&al, &base_frame, g)
                {
                    if al.perp {
                        (du, dv) = (-dv, du);
                    }
                    if al.flip {
                        (du, dv) = (-du, -dv);
                    }
                    let k = (q[0] - p[0]).hypot(q[1] - p[1]).max(1.0);
                    q = [p[0] + du * k, p[1] + dv * k];
                }
                let frame = base_frame
                    .child((p[0], p[1]), (q[0], q[1]), side)
                    .filter(|_| (q[0] - p[0]).hypot(q[1] - p[1]) > tol.max(1e-9))
                    .ok_or_else(|| Invalid("ось новой плоскости проекций не задана".into()))?;
                let plane = Plane3::from_point_normal(frame.o3, frame.eu.cross(frame.ev))
                    .ok_or_else(|| Invalid("плоскость не определена".into()))?;
                Geo::Aux(Box::new(AuxGeo { plane, frame, base_frame, base, parent }))
            }
        })
    })();
    match r {
        Ok(g) | Err(g) => g,
    }
}

/// Число отрезков ломаной параметрической кривой.
pub const CURVE_EQ_SAMPLES: usize = 360;

/// Точки параметрической кривой x(t), y(t), z(t) на [t0, t1] (n отрезков) и признак
/// замкнутости (начало совпало с концом).
pub fn eval_curve_eq(f: [&str; 3], t0: f64, t1: f64, n: usize) -> Result<(Vec<V3>, bool), String> {
    let mut e = Vec::new();
    for (name, s) in ["x", "y", "z"].iter().zip(f) {
        e.push(crate::expr::parse(s).map_err(|err| format!("{name}(t): {err}"))?);
    }
    if !(t0.is_finite() && t1.is_finite()) || (t1 - t0).abs() < 1e-12 {
        return Err("пустой интервал t".into());
    }
    let mut pts = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let t = t0 + (t1 - t0) * k as f64 / n as f64;
        let p = V3::new(e[0].eval(t), e[1].eval(t), e[2].eval(t));
        if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err(format!("значение не определено при t = {}", fmt(t)));
        }
        pts.push(p);
    }
    let size = pts.iter().fold(0.0f64, |m, p| m.max((*p - pts[0]).len()));
    let closed = pts.len() > 3 && (pts[n] - pts[0]).len() <= 1e-9 * size.max(1.0);
    if closed {
        pts.pop();
    }
    Ok((pts, closed))
}

/// Плоскость по следам (см. `Def::PlaneTraces`).
pub fn traces_plane(x: f64, ah: f64, af: f64) -> Option<Plane3> {
    let (ah, af) = (ah.to_radians(), af.to_radians());
    let dh = V3::new(ah.cos(), ah.sin(), 0.0);
    let df = V3::new(af.cos(), 0.0, af.sin());
    let n = dh.cross(df);
    if n.len() < 1e-9 {
        return None;
    }
    Plane3::from_point_normal(V3::new(x, 0.0, 0.0), n)
}

/// Обратное к `traces_plane`: точка схода следов на оси x и углы следов h₀ (в π₁,
/// y ≥ 0) и f₀ (в π₂, z ≥ 0) с осью x в градусах. `None` — плоскость ∥ оси x (точки
/// схода нет) или сама плоскость проекций π₁/π₂.
pub fn plane_to_traces(pl: Plane3) -> Option<(f64, f64, f64)> {
    let n = pl.n.normalized();
    if n.x.abs() < 1e-9 {
        return None;
    }
    let x = pl.d / pl.n.x;
    let mut dh = V3::new(n.y, -n.x, 0.0);
    let mut df = V3::new(n.z, 0.0, -n.x);
    if dh.y < 0.0 || (dh.y == 0.0 && dh.x < 0.0) {
        dh = -dh;
    }
    if df.z < 0.0 || (df.z == 0.0 && df.x < 0.0) {
        df = -df;
    }
    let ah = dh.y.atan2(dh.x).to_degrees();
    let af = df.z.atan2(df.x).to_degrees();
    traces_plane(x, ah, af)?;
    Some((x, ah, af))
}

/// Линия плоскости `pl` вида `kind` через точку `p` (точка вне плоскости
/// сначала проецируется на неё по нормали; для горизонтали — на высоте точки).
pub fn plane_line(pl: Plane3, p: V3, kind: PlaneLineKind) -> Result<Line3, String> {
    let e = kind.level();
    let level_dir = pl.n.cross(e);
    let what = match e {
        V3 { z, .. } if z != 0.0 => "π₁",
        V3 { y, .. } if y != 0.0 => "π₂",
        _ => "π₃",
    };
    if level_dir.len() < 1e-9 {
        return Err(match kind {
            PlaneLineKind::SlopeH | PlaneLineKind::SlopeV => format!("плоскость ∥ {what} — линии наибольшего наклона к ней нет"),
            _ => format!("плоскость ∥ {what} — любая её прямая параллельна {what}"),
        });
    }
    let on = p - pl.n * pl.signed_dist(p);
    let d = match kind {
        PlaneLineKind::SlopeH | PlaneLineKind::SlopeV => pl.n.cross(level_dir),
        _ => level_dir,
    };
    // главная линия — на уровне самой точки (горизонталь на её высоте и т. д.)
    let base = match kind {
        PlaneLineKind::H | PlaneLineKind::F | PlaneLineKind::P => match intersect_planes(pl, Plane3 { n: e, d: e.dot(p) }) {
            Some(l) => {
                let u = l.d.normalized();
                l.p + u * u.dot(p - l.p)
            }
            None => on,
        },
        _ => on,
    };
    Ok(Line3 { p: base, d: d.normalized() })
}

/// Отрезок прямой `l` внутри плоского выпуклого многоугольника `fig` (фигуры плоскости).
pub fn clip_to_polygon(l: Line3, fig: &[V3]) -> Option<(V3, V3)> {
    if fig.len() < 3 {
        return None;
    }
    let d = l.d.normalized();
    let n = (fig[1] - fig[0]).cross(fig[2] - fig[0]);
    if n.len() < 1e-12 {
        return None;
    }
    let scale = fig.iter().map(|p| (*p - fig[0]).len()).fold(0.0, f64::max).max(1e-9);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for k in 0..fig.len() {
        let (a, b) = (fig[k], fig[(k + 1) % fig.len()]);
        // пересечение прямой со стороной ab в плоскости: l.p + d t = a + (b − a) s
        let e = b - a;
        let w = d.cross(e);
        let den = w.dot(w);
        if den < 1e-18 * scale * scale {
            continue;
        }
        let r = a - l.p;
        let t = r.cross(e).dot(w) / den;
        let s = r.cross(d).dot(w) / den;
        if (-1e-9..=1.0 + 1e-9).contains(&s) {
            lo = lo.min(t);
            hi = hi.max(t);
        }
    }
    (hi > lo).then(|| (l.p + d * lo, l.p + d * hi))
}

/// Размер (диагональ габарита) поверхности или многогранника.
fn geo_extent(g: &Geo) -> Option<f64> {
    let tris = crate::sections::solid_tris(g)?;
    let mut lo = V3::new(f64::MAX, f64::MAX, f64::MAX);
    let mut hi = V3::new(f64::MIN, f64::MIN, f64::MIN);
    for t in &tris {
        for p in t {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
    }
    (!tris.is_empty()).then(|| (hi - lo).len())
}

/// Ближайшая к `p` точка треугольника abc и её барицентрические координаты.
fn closest_on_tri(p: V3, a: V3, b: V3, c: V3) -> (V3, [f64; 3]) {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let den = 1.0 / (va + vb + vc);
    let (v, w) = (vb * den, vc * den);
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

/// Нормаль к поверхности `surf` в её точке `p`. Для сферы — точно (по центру),
/// для остальных поверхностей — по сетке (нормали в узлах, интерполированные по
/// ближайшему треугольнику), для многогранника — нормаль грани.
pub fn surface_normal(scene: &Scene, g: &HashMap<Id, Geo>, surf: Id, p: V3) -> Result<V3, String> {
    let geo = g.get(&surf).ok_or("поверхность не определена")?;
    let ext = geo_extent(geo).ok_or("укажите поверхность или многогранник")?;
    let center = match scene.get(surf).map(|o| &o.def) {
        Some(Def::Sphere { c, .. } | Def::SphereCP { c, .. } | Def::Ellipsoid { c, .. }) => g.get(c).and_then(|x| x.as_point()),
        _ => None,
    };
    // точка должна лежать на поверхности (допуск — на огрубление сеткой)
    let mut best: Option<(f64, V3, usize, usize, usize, [f64; 3])> = None;
    match geo {
        Geo::Surface(sg) => {
            let nv = sg.nv();
            for (i0, i1) in sg.cells_u() {
                for j in 0..nv.saturating_sub(1) {
                    let quad = [(i0, j), (i1, j), (i1, j + 1), (i0, j + 1)];
                    for tri in [[0, 1, 2], [0, 2, 3]] {
                        let [a, b, c] = tri.map(|k| sg.grid[quad[k].0][quad[k].1]);
                        let (q, w) = closest_on_tri(p, a, b, c);
                        let d = (q - p).len();
                        // вырожденные треугольники (у вершины конуса) дают NaN — пропускаем
                        if d.is_finite() && w.iter().all(|x| x.is_finite()) && best.is_none_or(|x| d < x.0) {
                            // номер узла: i * nv + j
                            let id = |k: usize| quad[tri[k]].0 * nv + quad[tri[k]].1;
                            best = Some((d, q, id(0), id(1), id(2), w));
                        }
                    }
                }
            }
        }
        Geo::Poly(pg) => {
            for (k, t) in pg.tris().iter().enumerate() {
                let (q, w) = closest_on_tri(p, t[0], t[1], t[2]);
                let d = (q - p).len();
                if d.is_finite() && best.is_none_or(|x| d < x.0) {
                    best = Some((d, q, k, k, k, w));
                }
            }
        }
        _ => return Err("укажите поверхность или многогранник".into()),
    }
    let Some((dist, _, i0, i1, i2, w)) = best else { return Err("пустая поверхность".into()) };
    if dist > 0.02 * ext {
        return Err(format!("точка не лежит на поверхности (до неё {})", fmt(dist)));
    }
    if let Some(c) = center
        && let Some(Def::Sphere { .. } | Def::SphereCP { .. }) = scene.get(surf).map(|o| &o.def)
    {
        if (p - c).len() < 1e-9 {
            return Err("точка совпадает с центром сферы".into());
        }
        return Ok((p - c).normalized());
    }
    let n = match geo {
        Geo::Surface(sg) => {
            let nv = sg.nv();
            let ns = sg.normals();
            // вырожденные узлы (вершина конуса) дают нулевую или неопределённую нормаль
            let at = |k: usize| {
                let v = ns[k / nv][k % nv];
                if v.x.is_finite() && v.y.is_finite() && v.z.is_finite() { v } else { V3::ZERO }
            };
            at(i0) * w[0] + at(i1) * w[1] + at(i2) * w[2]
        }
        Geo::Poly(pg) => {
            let t = pg.tris()[i0];
            (t[1] - t[0]).cross(t[2] - t[0])
        }
        _ => V3::ZERO,
    };
    if n.len() < 1e-6 {
        return Err("в этой точке (вершина, ребро) касательная плоскость не определена".into());
    }
    Ok(n.normalized())
}

#[cfg(test)]
mod tests {
    #[test]
    fn aux_axis_alignment() {
        let mut s = Scene::demo_aux();
        let seg = s.objects.iter().find(|o| matches!(o.def, Def::Segment { .. })).unwrap().id;
        let a4 = s.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
        if let Some(Object { def: Def::AuxProj { q, align, .. }, .. }) = s.get_mut(a4) {
            *q = [q[0] + 37.0, q[1] - 11.0]; // сбиваем ось
            *align = Some(AuxAlign { line: seg, to: None, perp: false, flip: false });
        }
        let check = |s: &Scene, perp: bool| {
            let g = s.evaluate();
            let Some(Geo::Aux(ag)) = g.get(&a4) else { panic!("π4") };
            let Some(Geo::Segment(pa, pb)) = g.get(&seg) else { panic!("AB") };
            let d = ag.frame.epure_of(*pb);
            let c = ag.frame.epure_of(*pa);
            let len = (d.0 - c.0).hypot(d.1 - c.1);
            if perp {
                assert!(len < 1e-9);
            } else {
                assert!((len - (*pb - *pa).len()).abs() < 1e-9);
            }
        };
        check(&s, false);
        if let Some(Object { def: Def::AuxProj { align, .. }, .. }) = s.get_mut(a4) {
            *align = Some(AuxAlign { line: seg, to: None, perp: true, flip: false });
        }
        // ось ⊥ A′B′ ⇒ π₄ ⊥ AB только если AB ∥ π₁; здесь проверяем лишь что ось повернулась
        let g = s.evaluate();
        let Some(Geo::Aux(ag)) = g.get(&a4) else { panic!() };
        let Some(Geo::Segment(pa, pb)) = g.get(&seg) else { panic!() };
        let (u, w) = (ag.base_frame.st(*pa), ag.base_frame.st(*pb));
        let dir = ag.base_frame.st(ag.frame.o3 + ag.frame.eu);
        let o = ag.base_frame.st(ag.frame.o3);
        let dot = (w.0 - u.0) * (dir.0 - o.0) + (w.1 - u.1) * (dir.1 - o.1);
        assert!(dot.abs() < 1e-9);
    }

    #[test]
    fn aux_axis_two_points_and_no_flip() {
        let mut s = Scene::demo_aux();
        let pts: Vec<Id> = s.objects.iter().filter(|o| matches!(o.def, Def::Point { .. })).map(|o| o.id).collect();
        let a4 = s.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap().id;
        let (a, b) = (pts[0], pts[1]);
        if let Some(Object { def: Def::AuxProj { align, .. }, .. }) = s.get_mut(a4) {
            *align = Some(AuxAlign { line: a, to: Some(b), perp: false, flip: false });
        }
        let eu = |s: &Scene| {
            let g = s.evaluate();
            let Some(Geo::Aux(ag)) = g.get(&a4) else { panic!("π4") };
            let (pa, pb) = (g[&a].as_point().unwrap(), g[&b].as_point().unwrap());
            let f = ag.frame;
            let len = {
                let (u, w) = (f.epure_of(pa), f.epure_of(pb));
                (u.0 - w.0).hypot(u.1 - w.1)
            };
            assert!((len - (pb - pa).len()).abs() < 1e-9, "натуральная величина");
            ag.frame.eu
        };
        let e0 = eu(&s);
        // поворачиваем AB на ~170° в плане: ось следует за прямой без скачков
        let mut prev = e0;
        let (pa0, pb0) = (s.evaluate()[&a].as_point().unwrap(), s.evaluate()[&b].as_point().unwrap());
        let ang0 = (pb0.y - pa0.y).atan2(pb0.x - pa0.x);
        for k in 1..=17 {
            let ang = ang0 + (k as f64 * 10.0).to_radians();
            let pa = pa0;
            let r = 60.0;
            if let Some(Object { def: Def::Point { p }, .. }) = s.get_mut(b) {
                *p = V3::new(pa.x + r * ang.cos(), pa.y + r * ang.sin(), p.z);
            }
            let e = eu(&s);
            assert!(e.dot(prev) > 0.5, "ось перескочила на шаге {k}");
            prev = e;
        }
    }

    /// Сдвиг оси x₁₄ параллельно себе: расстояния проекций от оси не меняются,
    /// плоскости, построенные от π₄, едут вместе с ней.
    #[test]
    fn shift_aux_axis() {
        let mut s = Scene::demo_aux();
        let aux: Vec<Id> = s.objects.iter().filter(|o| o.def.kind() == Kind::Aux).map(|o| o.id).collect();
        let p = V3::new(37.0, 21.0, 14.0);
        let before = s.evaluate();
        let (Some(Geo::Aux(a4)), Some(Geo::Aux(a5))) = (before.get(&aux[0]), before.get(&aux[1])) else { panic!() };
        let (f4, f5) = (a4.frame, a5.frame);
        // сдвиг на 10 по нормали к оси (в поле π₁)
        let d = 10.0;
        let n = (f4.dv.0 * d, f4.dv.1 * d);
        let bf = a4.base_frame;
        s.shift_aux(aux[0], (n.0 * bf.du.0 + n.1 * bf.du.1, n.0 * bf.dv.0 + n.1 * bf.dv.1));
        let after = s.evaluate();
        let (Some(Geo::Aux(b4)), Some(Geo::Aux(b5))) = (after.get(&aux[0]), after.get(&aux[1])) else { panic!() };
        let sub = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0, a.1 - b.1);
        // ось сдвинулась на d по нормали, направление прежнее
        let o = sub(b4.frame.o2, f4.o2);
        assert!((o.0 * f4.dv.0 + o.1 * f4.dv.1 - d).abs() < 1e-9);
        assert!((b4.frame.du.0 - f4.du.0).abs() + (b4.frame.du.1 - f4.du.1).abs() < 1e-9);
        // расстояние Pᴵⱽ от оси x₁₄ (= z) не изменилось
        assert!((b4.frame.st(p).1 - f4.st(p).1).abs() < 1e-9);
        // π₅ сдвинулась на эпюре вместе с π₄
        let o5 = sub(b5.frame.o2, f5.o2);
        assert!((o5.0 - o.0).abs() + (o5.1 - o.1).abs() < 1e-9);
    }

    /// Вращение вокруг горизонтально-проецирующей оси: z не меняется, на эпюре
    /// проекция вращается вокруг центра против часовой стрелки; «∥ оси» даёт
    /// натуральную величину во фронтальной проекции.
    #[test]
    fn rotation_about_projecting_axis() {
        let f = Frame::main(Proj::H);
        let c = V3::new(10.0, 10.0, 0.0);
        let p = V3::new(20.0, 10.0, 7.0);
        let q = rotate_point(&f, c, p, 90.0);
        assert!((q.z - 7.0).abs() < 1e-9);
        // на эпюре (ось y вниз, как на экране) поворот — против часовой стрелки
        let e = |v: V3| f.epure_of(v);
        let (ec, ep, eq) = (e(c), e(p), e(q));
        let cross = (ep.0 - ec.0) * (eq.1 - ec.1) - (ep.1 - ec.1) * (eq.0 - ec.0);
        assert!(cross < 0.0, "ожидался поворот против часовой: {cross}");
        // ∥ оси x: после поворота y одинаковы, длина фронтальной проекции = длине отрезка
        let (a, b) = (V3::new(30.0, 5.0, 10.0), V3::new(10.0, 25.0, 40.0));
        for fr in [Frame::main(Proj::H), Frame::main(Proj::V)] {
            let t = align_angle(&fr, a, b).unwrap();
            let b1 = rotate_point(&fr, a, b, t);
            let (sa, sb) = (fr.st(a), fr.st(b1));
            assert!((sa.1 - sb.1).abs() < 1e-9, "{t}");
            assert!(((b1 - a).len() - (b - a).len()).abs() < 1e-9);
        }
    }

    #[test]
    fn point_from_aux_projections() {
        let s = Scene::demo_aux();
        let g = s.evaluate();
        let aux: Vec<Id> = s.objects.iter().filter(|o| o.def.kind() == Kind::Aux).map(|o| o.id).collect();
        let Some(Geo::Aux(a4)) = g.get(&aux[0]) else { panic!() };
        let Some(Geo::Aux(a5)) = g.get(&aux[1]) else { panic!() };
        let p = V3::new(37.0, 21.0, 14.0);
        for (f1, f2) in [(a4.base_frame, a4.frame), (a4.frame, a4.base_frame), (a5.base_frame, a5.frame), (a5.frame, a5.base_frame)] {
            let q = point_from_projections(&f1, f1.epure_of(p), &f2, f2.epure_of(p));
            assert!((q - p).len() < 1e-9, "{q:?}");
        }
        let (h, v) = (Frame::main(Proj::H), Frame::main(Proj::V));
        assert!((point_from_projections(&v, v.epure_of(p), &h, h.epure_of(p)) - p).len() < 1e-9);
    }

    #[test]
    fn aux_projection_true_length() {
        let s = Scene::demo_aux();
        let g = s.evaluate();
        let aux: Vec<&Object> = s.objects.iter().filter(|o| o.def.kind() == Kind::Aux).collect();
        assert_eq!(aux.len(), 2);
        let Some(Geo::Aux(a4)) = g.get(&aux[0].id) else { panic!("π4") };
        let Some(Geo::Aux(a5)) = g.get(&aux[1].id) else { panic!("π5") };
        let pa = V3::new(80.0, 15.0, 10.0);
        let pb = V3::new(30.0, 45.0, 50.0);
        let d2 = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        // ось x14 ∥ A′B′ ⇒ |AᴵⱽBᴵⱽ| = |AB|
        let f4 = a4.frame;
        assert!((d2(f4.epure_of(pa), f4.epure_of(pb)) - (pb - pa).len()).abs() < 1e-9);
        // расстояние Aᴵⱽ от оси x14 = z(A); Aᴵⱽ и A′ — по разные стороны оси
        let st = f4.st(pa);
        assert!((st.1 - 10.0).abs() < 1e-9);
        let base = Frame::main(Proj::H);
        let a1 = base.epure_of(pa);
        let side_a1 = (a1.0 - f4.o2.0) * f4.dv.0 + (a1.1 - f4.o2.1) * f4.dv.1;
        assert!(side_a1 < 0.0);
        // π₅ ⊥ AB ⇒ A⁵ ≡ B⁵; расстояние A⁵ от x45 = расстояние A′ от x14
        let f5 = a5.frame;
        assert!(d2(f5.epure_of(pa), f5.epure_of(pb)) < 1e-9);
        assert!((f5.st(pa).1 - (-side_a1)).abs() < 1e-9);
        // эпюр согласован с пространством: проекция на π₅ — основание перпендикуляра
        let foot = a5.foot(pa);
        assert!((f5.point3(f5.st(pa)) - foot).len() < 1e-9);
        assert_eq!(s.aux_index(aux[1].id), 5);
    }

    #[test]
    fn sections_demo_geometry() {
        let s = Scene::demo_sections();
        let g = s.evaluate();
        let id = |n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
        let pt = |n: &str| g[&id(n)].as_point().unwrap();
        // конус: x² + y² = (25(1 − z/60))² относительно оси
        let on_cone = |p: V3| ((p.x - 100.0).hypot(p.y - 45.0) - 25.0 * (1.0 - p.z / 60.0)).abs();
        // сечение лежит в плоскости α и на конусе
        let pl = g[&id("α")].as_plane().unwrap();
        let Geo::Curves(parts) = &g[&id("m")] else { panic!() };
        assert_eq!(parts.len(), 1);
        assert!(parts[0].1, "сечение конуса — замкнутая кривая");
        for p in &parts[0].0 {
            assert!(pl.signed_dist(*p).abs() < 1e-6);
            assert!(on_cone(*p) < 0.5, "{p:?}");
        }
        // натуральная величина: длины сохраняются
        let len = crate::sections::poly_len(&parts[0].0, true);
        let Geo::Flat(segs, _) = &g[&id("m₀")] else { panic!() };
        let flat: f64 = segs.iter().map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).sum();
        assert!((len - flat).abs() < 1e-6 * len, "{len} {flat}");
        // точки входа и выхода — на отрезке и на конусе, по порядку от D
        let (d, e) = (pt("D"), pt("E"));
        let (k, l) = (pt("K"), pt("L"));
        for p in [k, l] {
            assert!(on_cone(p) < 0.3, "{p:?}");
            assert!(((p - d).cross(e - d)).len() < 1e-6 * (e - d).len());
        }
        assert!((k - d).len() < (l - d).len());
        // точка на конусе: горизонтальная проекция задана, видимая — сверху (z больше)
        let m = pt("M");
        assert!((m.x - 108.0).abs() < 1e-9 && (m.y - 36.0).abs() < 1e-9);
        assert!(on_cone(m) < 0.3 && m.z > 0.0);
        // линия пересечения сферы и цилиндра — на обеих поверхностях
        let Geo::Curves(l) = &g[&id("l")] else { panic!() };
        for p in l.iter().flat_map(|c| c.0.iter()) {
            assert!(((*p - V3::new(370.0, 40.0, 30.0)).len() - 24.0).abs() < 0.6, "{p:?}");
            assert!(((p.x - 357.0).hypot(p.y - 40.0) - 13.0).abs() < 0.3, "{p:?}");
        }
    }

    #[test]
    fn unfold_cone_cylinder_sphere() {
        let mut s = Scene::demo_sections();
        let id = |s: &Scene, n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
        let (cone, cyl, sph) = (id(&s, "Λ"), id(&s, "Φ"), id(&s, "Σ"));
        let uc = s.add("Λ₀".into(), Def::Unfold { solid: cone, at: [0.0, 0.0] });
        let uy = s.add("Φ₀".into(), Def::Unfold { solid: cyl, at: [0.0, 0.0] });
        let us = s.add("Σ₀".into(), Def::Unfold { solid: sph, at: [0.0, 0.0] });
        let g = s.evaluate();
        // конус R = 25, h = 60: боковая πRl + основание πR²
        let l = (25.0f64 * 25.0 + 60.0 * 60.0).sqrt();
        let Geo::Sheet(sc) = &g[&uc] else { panic!() };
        let want = std::f64::consts::PI * 25.0 * (l + 25.0);
        assert!((sc.area() - want).abs() < 0.01 * want, "{} {want}", sc.area());
        // цилиндр r = 13, h = 62: 2πrh + 2πr²
        let Geo::Sheet(sy) = &g[&uy] else { panic!() };
        let want = std::f64::consts::TAU * 13.0 * (62.0 + 13.0);
        assert!((sy.area() - want).abs() < 0.01 * want, "{} {want}", sy.area());
        assert!(matches!(&g[&us], Geo::Invalid(e) if e.contains("развёртываются")));
        // точки K, L на конусе переносятся на развёртку
        let k = g[&id(&s, "K")].as_point().unwrap();
        assert!(sc.map_point(k).unwrap().1 < 1e-6);
    }

    #[test]
    fn poly_demo_section_on_development() {
        let s = Scene::demo_poly();
        let g = s.evaluate();
        let id = |n: &str| s.objects.iter().find(|o| o.name == n).unwrap().id;
        let Geo::Curves(parts) = &g[&id("m")] else { panic!() };
        let Geo::Sheet(sh) = &g[&id("Φ₀")] else { panic!() };
        let (p, c) = &parts[0];
        let l3 = crate::sections::poly_len(p, *c);
        let l2: f64 = sh.map_polyline(p, *c).iter().flat_map(|l| l.windows(2).map(|w| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1))).sum();
        assert!((l2 - l3).abs() < 1e-6 * l3, "{l2} {l3}");
    }

    #[test]
    fn point_on_surface_front_and_back() {
        let mut s = Scene::default();
        let c = s.add("O".into(), Def::Point { p: V3::new(0.0, 0.0, 30.0) });
        let sph = s.add("Σ".into(), Def::Sphere { c, r: 20.0 });
        let a = s.add("A".into(), Def::PointSurf { surf: sph, proj: Proj::H, uv: (5.0, 3.0), back: false });
        let b = s.add("B".into(), Def::PointSurf { surf: sph, proj: Proj::H, uv: (5.0, 3.0), back: true });
        let f = s.add("F".into(), Def::PointSurf { surf: sph, proj: Proj::V, uv: (0.0, 30.0), back: false });
        let out = s.add("X".into(), Def::PointSurf { surf: sph, proj: Proj::H, uv: (50.0, 0.0), back: false });
        let g = s.evaluate();
        let (pa, pb, pf) = (g[&a].as_point().unwrap(), g[&b].as_point().unwrap(), g[&f].as_point().unwrap());
        let dz = (400.0f64 - 34.0).sqrt();
        assert!((pa.z - (30.0 + dz)).abs() < 0.3 && (pb.z - (30.0 - dz)).abs() < 0.3, "{pa:?} {pb:?}");
        // на π₂ ближняя к наблюдателю — с большим y
        assert!((pf.y - 20.0).abs() < 0.3, "{pf:?}");
        assert!(matches!(g[&out], Geo::Invalid(_)));
    }

    #[test]
    fn demo_surfaces_valid() {
        for s in [
            Scene::demo_surfaces(),
            Scene::demo_loft(),
            Scene::demo_sections(),
            Scene::demo_poly(),
            Scene::demo_mediators(),
            Scene::demo_mediators2(),
            Scene::demo_mediators3(),
        ] {
            let g = s.evaluate();
            for o in &s.objects {
                assert!(
                    matches!(g.get(&o.id), Some(x) if !matches!(x, Geo::Invalid(_))),
                    "{} не вычислен: {:?}",
                    o.name,
                    g.get(&o.id).map(|g| match g {
                        Geo::Invalid(e) => e.clone(),
                        _ => String::new(),
                    })
                );
            }
        }
    }

    use super::*;

    #[test]
    fn demo_evaluates() {
        let s = Scene::demo();
        let g = s.evaluate();
        let k = s.objects.iter().find(|o| o.name == "K").unwrap();
        let p = g[&k.id].as_point().expect("K must exist");
        let pl = g[&s.objects.iter().find(|o| o.name == "α").unwrap().id].as_plane().unwrap();
        assert!(pl.signed_dist(p).abs() < 1e-6);
    }

    #[test]
    fn cascade() {
        let mut s = Scene::demo();
        let a = s.objects[0].id;
        s.remove_cascade(a);
        assert!(s.objects.iter().all(|o| o.name != "α" && o.name != "K"));
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    /// Сцена записывается с текущей версией формата и читается обратно без потерь.
    #[test]
    fn version_written_and_read() {
        let s = Scene::demo();
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.starts_with(&format!("{{\"version\":{FORMAT_VERSION},")), "{}", &json[..40]);
        assert_eq!(Scene::from_json(&json).unwrap(), s);
    }

    /// Старая сцена без версии (формат 0): «П₄» → «π₄», next_id вычисляется.
    #[test]
    fn legacy_scene_migrated() {
        let old = r#"{"objects":[
            {"id":0,"name":"A","def":{"Point":{"p":{"x":10,"y":20,"z":30}}}},
            {"id":1,"name":"B","def":{"Point":{"p":{"x":60,"y":5,"z":0}}}},
            {"id":2,"name":"П₄","def":{"AuxProj":{"base":"H","p":[0,0],"q":[50,30],"side":1}}}]}"#;
        let s = Scene::from_json(old).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.next_id, 3);
        assert!(s.objects.iter().any(|o| o.name == "π₄"), "{:?}", s.objects.iter().map(|o| &o.name).collect::<Vec<_>>());
    }

    /// Сцену из более новой версии не читаем молча — понятная ошибка.
    #[test]
    fn newer_version_rejected() {
        let newer = format!(r#"{{"version":{},"objects":[]}}"#, FORMAT_VERSION + 1);
        let e = Scene::from_json(&newer).unwrap_err();
        assert!(e.contains("более новой версией"), "{e}");
        assert!(Scene::from_json(r#"{"version":"x","objects":[]}"#).is_err());
        assert!(Scene::from_json("[1,2]").is_err());
    }
}
