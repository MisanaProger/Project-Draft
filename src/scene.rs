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

/// Вид проецирующей плоскости.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjKind {
    /// Горизонтально-проецирующая (⊥ П1).
    Horizontal,
    /// Фронтально-проецирующая (⊥ П2).
    Frontal,
    /// Профильно-проецирующая (⊥ П3).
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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

    // ----- кривые
    /// Окружность уровня: центр, плоскость окружности ∥ плоскости проекций.
    Circle { c: Id, axis: Axis, r: f64 },
    /// Окружность через три точки.
    Circle3P { a: Id, b: Id, c: Id },
    /// Кривая (сплайн) через точки.
    Spline { pts: Vec<Id>, closed: bool },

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
    /// Тор: центр, ось ⊥ плоскости уровня, радиусы R (до центра образующей) и r.
    Torus { c: Id, axis: Axis, big: f64, small: f64 },

    // ----- дополнительные плоскости проекций (способ замены плоскостей)
    /// Дополнительная плоскость проекций П₄ (П₅…), перпендикулярная `base`
    /// (П₁ или П₂). Новая ось проекций задана двумя точками `p`, `q` в поле
    /// `base` (координаты поля: для П₁ — (x, y), для П₂ — (x, z)).
    /// `side` (±1) — по какую сторону от новой оси откладываются новые проекции.
    AuxProj { base: Proj, p: [f64; 2], q: [f64; 2], side: f64 },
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
}

impl Def {
    pub fn kind(&self) -> Kind {
        match self {
            Def::Point { .. } | Def::PointLL { .. } | Def::PointLP { .. } => Kind::Point,
            Def::Segment { .. } | Def::Line { .. } | Def::LinePP { .. } => Kind::Linear,
            Def::Circle { .. } | Def::Circle3P { .. } | Def::Spline { .. } => Kind::Curve,
            Def::SurfCyl { .. }
            | Def::SurfCone { .. }
            | Def::SurfRuled { .. }
            | Def::SurfRev { .. }
            | Def::Sphere { .. }
            | Def::Torus { .. } => Kind::Surface,
            Def::AuxProj { .. } => Kind::Aux,
            _ => Kind::Plane,
        }
    }

    pub fn deps(&self) -> Vec<Id> {
        match *self {
            Def::Circle { c, .. } | Def::Sphere { c, .. } | Def::Torus { c, .. } => vec![c],
            Def::Circle3P { a, b, c } => vec![a, b, c],
            Def::Spline { ref pts, .. } => pts.clone(),
            Def::SurfCyl { dir, genr, bound } => std::iter::once(dir).chain([genr]).chain(bound).collect(),
            Def::SurfCone { dir, apex } => vec![dir, apex],
            Def::SurfRuled { a, b } => vec![a, b],
            Def::SurfRev { axis, genr } => vec![axis, genr],
            Def::Point { .. } | Def::PlaneLevel { .. } | Def::AuxProj { .. } => vec![],
            Def::PointLL { a, b }
            | Def::Segment { a, b }
            | Def::Line { a, b }
            | Def::LinePP { a, b }
            | Def::PlaneLL { a, b } => vec![a, b],
            Def::PointLP { line, plane } => vec![line, plane],
            Def::Plane3P { a, b, c } => vec![a, b, c],
            Def::PlanePL { p, line } | Def::PlanePerp { p, line } => vec![p, line],
            Def::PlaneProj { line, .. } => vec![line],
            Def::PlanePar { p, plane } => vec![p, plane],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    pub name: String,
    pub def: Def,
    pub color: [u8; 3],
    pub visible: bool,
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
    Surface(Box<SurfGeo>),
    Aux(AuxGeo),
    Invalid(String),
}

/// Вычисленная дополнительная плоскость проекций.
#[derive(Clone, Copy, Debug)]
pub struct AuxGeo {
    pub plane: Plane3,
    pub base: Proj,
    pub p: (f64, f64),
    /// Единичный направляющий вектор новой оси в координатах поля `base`.
    pub d: (f64, f64),
    pub side: f64,
}

impl AuxGeo {
    /// Точка пространства по координатам поля `base` и «высоте» над ним
    /// (для П₁ — z, для П₂ — y).
    pub fn lift(base: Proj, u: f64, v: f64, h: f64) -> V3 {
        match base {
            Proj::H => V3::new(u, v, h),
            Proj::V => V3::new(u, h, v),
            Proj::W => V3::new(h, u, v),
        }
    }
    /// Высота точки над плоскостью `base` — расстояние новой проекции от новой оси.
    pub fn height(&self, a: V3) -> f64 {
        match self.base {
            Proj::H => a.z,
            Proj::V => a.y,
            Proj::W => a.x,
        }
    }
    /// Положение новой проекции точки на эпюре (в координатах поля `base`):
    /// на перпендикуляре к новой оси, на расстоянии высоты от оси.
    pub fn epure_uv(&self, a: V3) -> (f64, f64) {
        let (u, v) = self.base.uv(a);
        let t = (u - self.p.0) * self.d.0 + (v - self.p.1) * self.d.1;
        let foot = (self.p.0 + self.d.0 * t, self.p.1 + self.d.1 * t);
        let n = self.normal();
        let h = self.height(a) * self.side;
        (foot.0 + n.0 * h, foot.1 + n.1 * h)
    }
    /// Нормаль к новой оси в поле `base`.
    pub fn normal(&self) -> (f64, f64) {
        (-self.d.1, self.d.0)
    }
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
    /// Линия как ломаная: отрезок или кривая (для направляющих поверхностей).
    pub fn as_path(&self) -> Option<(Vec<V3>, bool)> {
        match self {
            Geo::Segment(a, b) => Some((vec![*a, *b], false)),
            Geo::Curve(p, c) => Some((p.clone(), *c)),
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Scene {
    pub objects: Vec<Object>,
    pub next_id: Id,
    #[serde(default)]
    pub constraints: Vec<Constraint>,
}

const PALETTE: [[u8; 3]; 8] = [
    [220, 50, 47],
    [38, 139, 210],
    [133, 153, 0],
    [211, 54, 130],
    [203, 75, 22],
    [42, 161, 152],
    [108, 113, 196],
    [181, 137, 0],
];

const PLANE_NAMES: [&str; 12] = ["α", "β", "γ", "δ", "ε", "ζ", "θ", "λ", "μ", "σ", "τ", "ω"];

impl Scene {
    pub fn get(&self, id: Id) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    /// Свободное имя для нового объекта данного вида.
    pub fn suggest_name(&self, k: Kind) -> String {
        let taken = |n: &str| self.objects.iter().any(|o| o.name == n);
        let candidates: Vec<String> = match k {
            Kind::Point => ('A'..='Z')
                .filter(|c| *c != 'O')
                .map(|c| c.to_string())
                .collect(),
            Kind::Linear => ('a'..='z')
                .filter(|c| !matches!(c, 'x' | 'y' | 'z' | 'o'))
                .map(|c| c.to_string())
                .collect(),
            Kind::Plane => PLANE_NAMES.iter().map(|s| s.to_string()).collect(),
            Kind::Curve => ["k", "l", "n", "q", "r", "s", "t", "u", "v", "w"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            Kind::Aux => ["П₄", "П₅", "П₆", "П₇", "П₈"].iter().map(|s| s.to_string()).collect(),
            Kind::Surface => ["Φ", "Ψ", "Ω", "Λ", "Θ", "Δ", "Γ", "Ξ"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        };
        for round in 0.. {
            for c in &candidates {
                let n = if round == 0 {
                    c.clone()
                } else {
                    format!("{c}{round}")
                };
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
        let name = if name.trim().is_empty() {
            self.suggest_name(def.kind())
        } else {
            name.trim().to_string()
        };
        let color = PALETTE[(id as usize) % PALETTE.len()];
        self.objects.push(Object {
            id,
            name,
            def,
            color,
            visible: true,
        });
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
        self.constraints
            .retain(|c| !c.kind.refs().iter().any(|r| dead.contains(r)));
    }

    pub fn add_constraint(&mut self, kind: CKind, proj: Proj) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        self.constraints.push(Constraint {
            id,
            kind,
            proj,
            enabled: true,
        });
        id
    }

    /// Номер дополнительной плоскости проекций (П₄ → 4, П₅ → 5…).
    pub fn aux_index(&self, id: Id) -> u8 {
        let k = self
            .objects
            .iter()
            .take_while(|o| o.id != id)
            .filter(|o| o.def.kind() == Kind::Aux)
            .count();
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
        let n = |id: Id| {
            self.get(id)
                .map(|o| o.name.clone())
                .unwrap_or_else(|| "?".into())
        };
        match *def {
            Def::Point { p } => format!("({}; {}; {})", fmt(p.x), fmt(p.y), fmt(p.z)),
            Def::PointLL { a, b } => format!("{} ∩ {}", n(a), n(b)),
            Def::PointLP { line, plane } => format!("{} ∩ {}", n(line), n(plane)),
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
            Def::Circle { c, axis, r } => {
                let lvl = match axis {
                    Axis::Z => "∥ П₁",
                    Axis::Y => "∥ П₂",
                    Axis::X => "∥ П₃",
                };
                format!("окружность ({}, R = {}) {lvl}", n(c), fmt(r))
            }
            Def::Circle3P { a, b, c } => format!("окружность ({}, {}, {})", n(a), n(b), n(c)),
            Def::Spline { ref pts, closed } => format!(
                "кривая ({}){}",
                pts.iter().map(|p| n(*p)).collect::<Vec<_>>().join(", "),
                if closed { ", замкнутая" } else { "" }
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
            Def::AuxProj { base, .. } => format!("доп. плоскость проекций ⊥ {}", base.name()),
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
        let sigma = s.add(
            "Σ".into(),
            Def::PlaneProj { kind: ProjKind::Horizontal, line: de },
        );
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
    /// величины, параллельный ей отрезок CD (параллельность проекций в П₁ и П₂),
    /// точка K ∈ AB и перпендикуляр KE (прямой угол проецируется на П₁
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
    /// Пример способа замены плоскостей проекций: новая плоскость П₄ ⊥ П₁,
    /// параллельная отрезку AB, — на неё AB проецируется в натуральную величину.
    pub fn demo_aux() -> Scene {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(80.0, 15.0, 10.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 45.0, 50.0) });
        s.add("AB".into(), Def::Segment { a, b });
        let c = s.add("C".into(), Def::Point { p: V3::new(60.0, 50.0, 25.0) });
        let _ = c;
        // ось x₁₄ ∥ A′B′
        s.add(
            "П₄".into(),
            Def::AuxProj { base: Proj::H, p: [84.0, 22.0], q: [34.0, 52.0], side: -1.0 },
        );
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
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r}")
    }
}

fn eval_def(def: &Def, g: &HashMap<Id, Geo>, scene: &Scene, tol: f64) -> Geo {
    use Geo::Invalid;
    let name = |id: Id| scene.get(id).map(|o| o.name.clone()).unwrap_or_default();
    let point = |id: Id| -> Result<V3, Geo> {
        g.get(&id)
            .and_then(|x| x.as_point())
            .ok_or_else(|| Invalid(format!("точка {} не определена", name(id))))
    };
    let line = |id: Id| -> Result<Line3, Geo> {
        g.get(&id)
            .and_then(|x| x.as_line())
            .filter(|l| l.d.len() > EPS)
            .ok_or_else(|| Invalid(format!("прямая {} не определена", name(id))))
    };
    let path = |id: Id| -> Result<(Vec<V3>, bool), Geo> {
        g.get(&id)
            .and_then(|x| x.as_path())
            .ok_or_else(|| Invalid(format!("линия {} не определена (нужен отрезок или кривая)", name(id))))
    };
    let plane = |id: Id| -> Result<Plane3, Geo> {
        g.get(&id)
            .and_then(|x| x.as_plane())
            .ok_or_else(|| Invalid(format!("плоскость {} не определена", name(id))))
    };

    let r: Result<Geo, Geo> = (|| {
        Ok(match *def {
            Def::Point { p } => Geo::Point(p),
            Def::PointLL { a, b } => {
                match intersect_lines(line(a)?, line(b)?, tol.max(1e-6)) {
                    LineLineResult::Point(p) => Geo::Point(p),
                    LineLineResult::Parallel => Invalid("прямые параллельны".into()),
                    LineLineResult::Skew(d) => {
                        Invalid(format!("прямые скрещиваются (расстояние {})", fmt(d)))
                    }
                }
            }
            Def::PointLP { line: l, plane: p } => match intersect_line_plane(line(l)?, plane(p)?) {
                Some(x) => Geo::Point(x),
                None => Invalid("прямая параллельна плоскости".into()),
            },
            Def::Segment { a, b } => {
                let (a, b) = (point(a)?, point(b)?);
                if (a - b).len() < EPS {
                    Invalid("точки совпадают".into())
                } else {
                    Geo::Segment(a, b)
                }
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
            Def::Circle { c, axis, r } => {
                if r <= 0.0 {
                    return Err(Invalid("радиус должен быть положительным".into()));
                }
                Geo::Curve(sf::circle(point(c)?, axis_vec(axis), r, 96), true)
            }
            Def::Circle3P { a, b, c } => {
                match sf::circle_3p(point(a)?, point(b)?, point(c)?, 96) {
                    Some(p) => Geo::Curve(p, true),
                    None => Invalid("точки лежат на одной прямой".into()),
                }
            }
            Def::Spline { ref pts, closed } => {
                let p: Vec<V3> = pts.iter().map(|id| point(*id)).collect::<Result<_, _>>()?;
                if p.len() < 2 || (closed && p.len() < 3) {
                    return Err(Invalid("мало точек".into()));
                }
                Geo::Curve(sf::spline(&p, closed, 16), closed)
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
            Def::Torus { c, axis, big, small } => {
                if big <= 0.0 || small <= 0.0 {
                    return Err(Invalid("радиусы должны быть положительными".into()));
                }
                Geo::Surface(Box::new(sf::torus(point(c)?, axis_vec(axis), big, small)))
            }
            Def::AuxProj { base, p, q, side } => {
                let (du, dv) = (q[0] - p[0], q[1] - p[1]);
                let l = du.hypot(dv);
                if l < tol.max(1e-9) || base == Proj::W {
                    return Err(Invalid("ось новой плоскости проекций не задана".into()));
                }
                let a = AuxGeo::lift(base, p[0], p[1], 0.0);
                let b = AuxGeo::lift(base, q[0], q[1], 0.0);
                let c = AuxGeo::lift(base, p[0], p[1], 1.0);
                let plane = Plane3::from_points(a, b, c)
                    .ok_or_else(|| Invalid("плоскость не определена".into()))?;
                Geo::Aux(AuxGeo {
                    plane,
                    base,
                    p: (p[0], p[1]),
                    d: (du / l, dv / l),
                    side: if side < 0.0 { -1.0 } else { 1.0 },
                })
            }
        })
    })();
    match r {
        Ok(g) | Err(g) => g,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn aux_projection_true_length() {
        let s = Scene::demo_aux();
        let g = s.evaluate();
        let aux = s.objects.iter().find(|o| o.def.kind() == Kind::Aux).unwrap();
        let Some(Geo::Aux(ag)) = g.get(&aux.id) else { panic!("aux") };
        let pa = V3::new(80.0, 15.0, 10.0);
        let pb = V3::new(30.0, 45.0, 50.0);
        let (a4, b4) = (ag.epure_uv(pa), ag.epure_uv(pb));
        // ось ∥ A′B′ ⇒ |AᴵⱽBᴵⱽ| = |AB|
        let l4 = (a4.0 - b4.0).hypot(a4.1 - b4.1);
        assert!((l4 - (pb - pa).len()).abs() < 1e-9);
        // расстояние новой проекции от оси = z
        let (u, v) = (a4.0 - ag.p.0, a4.1 - ag.p.1);
        let dist = (u * ag.d.1 - v * ag.d.0).abs();
        assert!((dist - 10.0).abs() < 1e-9);
        assert_eq!(s.aux_index(aux.id), 4);
    }

    #[test]
    fn demo_surfaces_valid() {
        let s = Scene::demo_surfaces();
        let g = s.evaluate();
        for o in &s.objects {
            assert!(!matches!(g.get(&o.id), Some(Geo::Invalid(_))), "{} invalid: {:?}", o.name, g.get(&o.id).map(|g| matches!(g, Geo::Invalid(_))));
        }
    }

    use super::*;

    #[test]
    fn demo_evaluates() {
        let s = Scene::demo();
        let g = s.evaluate();
        let k = s.objects.iter().find(|o| o.name == "K").unwrap();
        let p = g[&k.id].as_point().expect("K must exist");
        let pl = g[&s.objects.iter().find(|o| o.name == "α").unwrap().id]
            .as_plane()
            .unwrap();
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
