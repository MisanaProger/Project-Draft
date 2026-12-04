//! Геометрические ограничения (параллельность, перпендикулярность,
//! принадлежность, размеры, углы) и численный решатель.
//!
//! Неизвестные — координаты свободных точек (заданных координатами).
//! Решатель — метод Левенберга–Марквардта с конечно-разностным якобианом:
//! минимизирует сумму квадратов невязок, а демпфирование даёт решения с
//! наименьшим смещением точек относительно текущего положения.

use crate::geom::*;
use crate::scene::{Def, Geo, Id, Kind, Scene, fmt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Плоскость проекций для ограничения «угол наклона».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjPlane {
    P1,
    P2,
    P3,
}

impl ProjPlane {
    pub fn normal(self) -> V3 {
        match self {
            ProjPlane::P1 => V3::Z,
            ProjPlane::P2 => V3::Y,
            ProjPlane::P3 => V3::X,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            ProjPlane::P1 => "П₁",
            ProjPlane::P2 => "П₂",
            ProjPlane::P3 => "П₃",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CKind {
    /// Точка закреплена (не двигается решателем).
    Fix { p: Id },
    /// Параллельность (прямые и/или плоскости).
    Parallel { a: Id, b: Id },
    /// Перпендикулярность (прямые и/или плоскости).
    Perp { a: Id, b: Id },
    /// Принадлежность точки прямой или плоскости.
    Incident { p: Id, obj: Id },
    /// Расстояние от точки до точки, прямой или плоскости.
    Distance { a: Id, b: Id, value: f64 },
    /// Длина отрезка.
    Length { seg: Id, value: f64 },
    /// Угол между прямыми/отрезками/плоскостями, в градусах.
    Angle { a: Id, b: Id, value: f64 },
    /// Угол наклона прямой (или плоскости) к плоскости проекций, в градусах.
    AngleProj { a: Id, plane: ProjPlane, value: f64 },
}

impl CKind {
    pub fn refs(&self) -> Vec<Id> {
        match *self {
            CKind::Fix { p } => vec![p],
            CKind::Parallel { a, b }
            | CKind::Perp { a, b }
            | CKind::Distance { a, b, .. }
            | CKind::Angle { a, b, .. } => vec![a, b],
            CKind::Incident { p, obj } => vec![p, obj],
            CKind::Length { seg, .. } => vec![seg],
            CKind::AngleProj { a, .. } => vec![a],
        }
    }
    pub fn value_mut(&mut self) -> Option<&mut f64> {
        match self {
            CKind::Distance { value, .. }
            | CKind::Length { value, .. }
            | CKind::Angle { value, .. }
            | CKind::AngleProj { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn is_angle(&self) -> bool {
        matches!(self, CKind::Angle { .. } | CKind::AngleProj { .. })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Constraint {
    pub id: Id,
    pub kind: CKind,
    pub enabled: bool,
}

/// Весовой масштаб: переводит угловые невязки (радианы) в «длину».
const L: f64 = 100.0;

/// Направляющий элемент объекта: прямая → направление, плоскость → нормаль.
enum Dir {
    Line(V3, bool), // (единичный вектор, ориентирован ли — отрезок)
    Plane(V3),
}

fn dir_of(g: &Geo) -> Option<Dir> {
    match g {
        Geo::Segment(a, b) => Some(Dir::Line((*b - *a).normalized(), true)),
        Geo::Line(l) => Some(Dir::Line(l.d.normalized(), false)),
        Geo::Plane(p, _) => Some(Dir::Plane(p.n)),
        _ => None,
    }
}

fn v3(v: V3) -> Vec<f64> {
    vec![v.x * L, v.y * L, v.z * L]
}

/// Угол между направлениями прямых: для отрезков 0..180°, иначе 0..90°.
fn line_angle(a: V3, oa: bool, b: V3, ob: bool) -> f64 {
    let c = a.cross(b).len();
    let d = a.dot(b);
    if oa && ob { c.atan2(d) } else { c.atan2(d.abs()) }
}

/// Текущее значение угла между двумя объектами (радианы).
fn angle_between(da: &Dir, db: &Dir) -> f64 {
    match (da, db) {
        (Dir::Line(a, oa), Dir::Line(b, ob)) => line_angle(*a, *oa, *b, *ob),
        (Dir::Line(a, _), Dir::Plane(n)) | (Dir::Plane(n), Dir::Line(a, _)) => {
            a.dot(*n).abs().atan2(a.cross(*n).len())
        }
        (Dir::Plane(a), Dir::Plane(b)) => line_angle(*a, false, *b, false),
    }
}

fn point_dist(p: V3, g: &Geo) -> Option<f64> {
    Some(match g {
        Geo::Point(q) => (p - *q).len(),
        Geo::Plane(pl, _) => pl.signed_dist(p).abs(),
        _ => {
            let l = g.as_line()?;
            (p - l.p).cross(l.d.normalized()).len()
        }
    })
}

/// Измеренное значение размерного ограничения (мм или градусы).
pub fn measure(kind: &CKind, geo: &HashMap<Id, Geo>) -> Option<f64> {
    let g = |id: Id| geo.get(&id);
    match *kind {
        CKind::Distance { a, b, .. } => {
            let (ga, gb) = (g(a)?, g(b)?);
            if let Some(p) = ga.as_point() {
                point_dist(p, gb)
            } else {
                point_dist(gb.as_point()?, ga)
            }
        }
        CKind::Length { seg, .. } => match g(seg)? {
            Geo::Segment(a, b) => Some((*b - *a).len()),
            _ => None,
        },
        CKind::Angle { a, b, .. } => {
            Some(angle_between(&dir_of(g(a)?)?, &dir_of(g(b)?)?).to_degrees())
        }
        CKind::AngleProj { a, plane, .. } => {
            Some(angle_between(&dir_of(g(a)?)?, &Dir::Plane(plane.normal())).to_degrees())
        }
        _ => None,
    }
}

/// Невязки ограничения (в единицах длины). `None` — геометрия не определена.
pub fn residuals(kind: &CKind, geo: &HashMap<Id, Geo>) -> Option<Vec<f64>> {
    let g = |id: Id| geo.get(&id);
    Some(match *kind {
        CKind::Fix { .. } => vec![],
        CKind::Parallel { a, b } => match (dir_of(g(a)?)?, dir_of(g(b)?)?) {
            (Dir::Line(a, _), Dir::Line(b, _)) | (Dir::Plane(a), Dir::Plane(b)) => v3(a.cross(b)),
            (Dir::Line(d, _), Dir::Plane(n)) | (Dir::Plane(n), Dir::Line(d, _)) => {
                vec![d.dot(n) * L]
            }
        },
        CKind::Perp { a, b } => match (dir_of(g(a)?)?, dir_of(g(b)?)?) {
            (Dir::Line(a, _), Dir::Line(b, _)) | (Dir::Plane(a), Dir::Plane(b)) => {
                vec![a.dot(b) * L]
            }
            (Dir::Line(d, _), Dir::Plane(n)) | (Dir::Plane(n), Dir::Line(d, _)) => v3(d.cross(n)),
        },
        CKind::Incident { p, obj } => {
            let p = g(p)?.as_point()?;
            match g(obj)? {
                Geo::Plane(pl, _) => vec![pl.signed_dist(p)],
                other => {
                    let l = other.as_line()?;
                    let r = (p - l.p).cross(l.d.normalized());
                    vec![r.x, r.y, r.z]
                }
            }
        }
        CKind::Distance { value, .. } | CKind::Length { value, .. } => {
            vec![measure(kind, geo)? - value]
        }
        CKind::Angle { value, .. } | CKind::AngleProj { value, .. } => {
            vec![(measure(kind, geo)? - value).to_radians() * L]
        }
    })
}

/// Максимальная невязка (для индикации «выполнено / нет»).
pub fn error(kind: &CKind, geo: &HashMap<Id, Geo>) -> Option<f64> {
    residuals(kind, geo).map(|r| r.iter().fold(0.0f64, |m, x| m.max(x.abs())))
}

pub const SATISFIED: f64 = 1e-3;

/// Какие виды объектов допустимы в каждом аргументе ограничения.
pub fn describe(kind: &CKind, scene: &Scene) -> String {
    let n = |id: Id| scene.get(id).map(|o| o.name.clone()).unwrap_or("?".into());
    match *kind {
        CKind::Fix { p } => format!("{} закреплена", n(p)),
        CKind::Parallel { a, b } => format!("{} ∥ {}", n(a), n(b)),
        CKind::Perp { a, b } => format!("{} ⊥ {}", n(a), n(b)),
        CKind::Incident { p, obj } => format!("{} ∈ {}", n(p), n(obj)),
        CKind::Distance { a, b, value } => format!("|{}, {}| = {}", n(a), n(b), fmt(value)),
        CKind::Length { seg, value } => format!("|{}| = {}", n(seg), fmt(value)),
        CKind::Angle { a, b, value } => format!("∠({}, {}) = {}°", n(a), n(b), fmt(value)),
        CKind::AngleProj { a, plane, value } => {
            format!("∠({}, {}) = {}°", n(a), plane.name(), fmt(value))
        }
    }
}

/// Короткий значок ограничения для подписи на чертеже.
pub fn glyph(kind: &CKind) -> String {
    match *kind {
        CKind::Fix { .. } => "⚓".into(),
        CKind::Parallel { .. } => "∥".into(),
        CKind::Perp { .. } => "⊥".into(),
        CKind::Incident { .. } => "∈".into(),
        CKind::Distance { value, .. } | CKind::Length { value, .. } => fmt(value),
        CKind::Angle { value, .. } => format!("{}°", fmt(value)),
        CKind::AngleProj { plane, value, .. } => format!("{}° к {}", fmt(value), plane.name()),
    }
}

/// Проверка допустимости аргументов перед созданием.
pub fn validate(kind: &CKind, scene: &Scene) -> Result<(), String> {
    let k = |id: Id| scene.get(id).map(|o| o.def.kind());
    let dir = |id: Id| matches!(k(id), Some(Kind::Linear | Kind::Plane));
    let ok = match *kind {
        CKind::Fix { p } => matches!(scene.get(p).map(|o| &o.def), Some(Def::Point { .. })),
        CKind::Parallel { a, b } | CKind::Perp { a, b } | CKind::Angle { a, b, .. } => {
            dir(a) && dir(b)
        }
        CKind::Incident { p, obj } => k(p) == Some(Kind::Point) && dir(obj),
        CKind::Distance { a, b, .. } => {
            k(a) == Some(Kind::Point) && k(b).is_some()
                || k(b) == Some(Kind::Point) && k(a).is_some()
        }
        CKind::Length { seg, .. } => {
            matches!(scene.get(seg).map(|o| &o.def), Some(Def::Segment { .. }))
        }
        CKind::AngleProj { a, .. } => dir(a),
    };
    if !ok {
        return Err(match kind {
            CKind::Fix { .. } => "Закрепить можно только точку, заданную координатами",
            CKind::Length { .. } => "Длина задаётся только для отрезка",
            CKind::Distance { .. } => "Расстояние: одна из величин должна быть точкой",
            _ => "Неподходящие объекты для этого ограничения",
        }
        .into());
    }
    let r = kind.refs();
    if r.len() == 2 && r[0] == r[1] {
        return Err("Выбраны одинаковые объекты".into());
    }
    Ok(())
}

/// Подогнать свободные точки под включённые ограничения.
/// `drags` — координаты, которые пользователь только что задал (перетаскиванием
/// или вводом): решатель старается оставить их как можно ближе к заданным,
/// но выполнение ограничений важнее.
pub fn solve(scene: &mut Scene, drags: &[(Id, [bool; 3])]) -> f64 {
    let active: Vec<CKind> = scene
        .constraints
        .iter()
        .filter(|c| c.enabled && !matches!(c.kind, CKind::Fix { .. }))
        .map(|c| c.kind.clone())
        .collect();
    if active.is_empty() {
        return 0.0;
    }
    let fixed: HashSet<Id> = scene
        .constraints
        .iter()
        .filter(|c| c.enabled)
        .filter_map(|c| match c.kind {
            CKind::Fix { p } => Some(p),
            _ => None,
        })
        .collect();

    // свободные точки, от которых зависят объекты ограничений
    let mut involved: HashSet<Id> = active.iter().flat_map(|k| k.refs()).collect();
    for o in scene.objects.iter().rev() {
        if involved.contains(&o.id) {
            involved.extend(o.def.deps());
        }
    }
    let mut vars: Vec<(usize, usize)> = Vec::new();
    let mut pulls: Vec<(usize, f64)> = Vec::new();
    for (i, o) in scene.objects.iter().enumerate() {
        let Def::Point { p } = o.def else { continue };
        if !involved.contains(&o.id) || fixed.contains(&o.id) {
            continue;
        }
        let drag = drags.iter().find(|l| l.0 == o.id).map(|l| l.1).unwrap_or([false; 3]);
        for (c, dragged) in drag.into_iter().enumerate() {
            if dragged {
                pulls.push((vars.len(), p.get(c)));
            }
            vars.push((i, c));
        }
    }
    if vars.is_empty() {
        let geo = scene.evaluate();
        return active
            .iter()
            .filter_map(|k| error(k, &geo))
            .fold(0.0, f64::max);
    }
    if !pulls.is_empty() {
        // 1) ограничения + слабое притяжение к положению курсора
        lm(scene, &vars, &active, &pulls, 0.05);
    }
    // 2) только ограничения, с наименьшим смещением от найденного положения
    lm(scene, &vars, &active, &[], 0.0)
}

/// Метод Левенберга–Марквардта. Возвращает наибольшую невязку ограничений.
fn lm(
    scene: &mut Scene,
    vars: &[(usize, usize)],
    active: &[CKind],
    pulls: &[(usize, f64)],
    w: f64,
) -> f64 {
    let set = |s: &mut Scene, x: &[f64]| {
        for (k, &(i, c)) in vars.iter().enumerate() {
            if let Def::Point { p } = &mut s.objects[i].def {
                match c {
                    0 => p.x = x[k],
                    1 => p.y = x[k],
                    _ => p.z = x[k],
                }
            }
        }
    };
    // невязки: (все, только ограничения)
    let eval = |s: &Scene, x: &[f64]| -> Option<(Vec<f64>, usize)> {
        let geo = s.evaluate();
        let mut r = Vec::new();
        for k in active {
            r.extend(residuals(k, &geo)?);
        }
        let nc = r.len();
        for &(k, t) in pulls {
            r.push(w * (x[k] - t));
        }
        Some((r, nc))
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let max_c = |r: &[f64], nc: usize| r[..nc].iter().fold(0.0f64, |a, b| a.max(b.abs()));

    let mut x: Vec<f64> = vars
        .iter()
        .map(|&(i, c)| match scene.objects[i].def {
            Def::Point { p } => p.get(c),
            _ => 0.0,
        })
        .collect();
    let Some((mut r, nc)) = eval(scene, &x) else {
        return f64::INFINITY;
    };
    let n = vars.len();
    let m = r.len();
    let mut c0 = cost(&r);
    let mut mu = 1e-3;
    let mut work = scene.clone();

    for _ in 0..60 {
        if c0 < 1e-18 {
            break;
        }
        // якобиан конечными разностями
        let mut jac = vec![0.0; m * n];
        for j in 0..n {
            let h = 1e-6 * (1.0 + x[j].abs());
            let mut xp = x.clone();
            xp[j] += h;
            set(&mut work, &xp);
            let Some((rp, _)) = eval(&work, &xp) else { continue };
            for i in 0..m {
                jac[i * n + j] = (rp[i] - r[i]) / h;
            }
        }
        // нормальные уравнения
        let mut a = vec![0.0; n * n];
        let mut g = vec![0.0; n];
        for i in 0..m {
            let row = &jac[i * n..(i + 1) * n];
            for j in 0..n {
                if row[j] == 0.0 {
                    continue;
                }
                g[j] += row[j] * r[i];
                for k in 0..n {
                    a[j * n + k] += row[j] * row[k];
                }
            }
        }
        let scale = ((0..n).map(|j| a[j * n + j]).sum::<f64>() / n as f64).max(1e-12);
        let mut accepted = false;
        for _ in 0..12 {
            let mut aa = a.clone();
            for j in 0..n {
                aa[j * n + j] += mu * scale;
            }
            let rhs: Vec<f64> = g.iter().map(|v| -v).collect();
            let Some(dx) = solve_linear(aa, rhs, n) else {
                mu *= 10.0;
                continue;
            };
            let xn: Vec<f64> = x.iter().zip(&dx).map(|(a, b)| a + b).collect();
            set(&mut work, &xn);
            if let Some((rn, _)) = eval(&work, &xn) {
                let cn = cost(&rn);
                if cn < c0 {
                    x = xn;
                    r = rn;
                    c0 = cn;
                    mu = (mu * 0.3).max(1e-12);
                    accepted = true;
                    break;
                }
            }
            mu *= 10.0;
        }
        if !accepted {
            break;
        }
    }
    set(scene, &x);
    max_c(&r, nc)
}

/// Решение плотной СЛАУ методом Гаусса с выбором главного элемента.
fn solve_linear(mut a: Vec<f64>, mut b: Vec<f64>, n: usize) -> Option<Vec<f64>> {
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i * n + col].abs().total_cmp(&a[j * n + col].abs()))?;
        if a[piv * n + col].abs() < 1e-300 {
            return None;
        }
        if piv != col {
            for k in 0..n {
                a.swap(piv * n + k, col * n + k);
            }
            b.swap(piv, col);
        }
        let d = a[col * n + col];
        for i in col + 1..n {
            let f = a[i * n + col] / d;
            if f == 0.0 {
                continue;
            }
            for k in col..n {
                a[i * n + k] -= f * a[col * n + k];
            }
            b[i] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[i * n + k] * x[k];
        }
        x[i] = s / a[i * n + i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Опорная точка для подписи ограничения на чертеже.
pub fn anchor(kind: &CKind, geo: &HashMap<Id, Geo>, bx: &Aabb) -> Option<V3> {
    let first = kind.refs()[0];
    let target = match kind {
        CKind::Incident { p, .. } => *p,
        _ => first,
    };
    Some(match geo.get(&target)? {
        Geo::Point(p) => *p,
        Geo::Segment(a, b) => (*a + *b) * 0.5,
        Geo::Line(l) => {
            let (a, b) = bx.clip_line(*l)?;
            a + (b - a) * 0.35
        }
        Geo::Plane(pl, pts) => {
            if pts.is_empty() {
                let poly = bx.clip_plane(*pl);
                if poly.is_empty() {
                    return None;
                }
                poly.iter().fold(V3::ZERO, |s, p| s + *p) / poly.len() as f64
            } else {
                pts.iter().fold(V3::ZERO, |s, p| s + *p) / pts.len() as f64
            }
        }
        Geo::Invalid(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(s: &mut Scene, n: &str, x: f64, y: f64, z: f64) -> Id {
        s.add(n.into(), Def::Point { p: V3::new(x, y, z) })
    }

    #[test]
    fn parallel_and_length() {
        let mut s = Scene::default();
        let a = pt(&mut s, "A", 0.0, 10.0, 10.0);
        let b = pt(&mut s, "B", 50.0, 20.0, 30.0);
        let c = pt(&mut s, "C", 0.0, 40.0, 0.0);
        let d = pt(&mut s, "D", 30.0, 45.0, 40.0);
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let cd = s.add("CD".into(), Def::Segment { a: c, b: d });
        s.add_constraint(CKind::Fix { p: a });
        s.add_constraint(CKind::Fix { p: b });
        s.add_constraint(CKind::Parallel { a: ab, b: cd });
        s.add_constraint(CKind::Length { seg: cd, value: 25.0 });
        let err = solve(&mut s, &[]);
        assert!(err < 1e-6, "err {err}");
        let g = s.evaluate();
        assert!((measure(&CKind::Length { seg: cd, value: 0.0 }, &g).unwrap() - 25.0).abs() < 1e-6);
        // A и B не сдвинулись
        assert_eq!(g[&a].as_point().unwrap(), V3::new(0.0, 10.0, 10.0));
    }

    #[test]
    fn angle_perp_incident() {
        let mut s = Scene::default();
        let a = pt(&mut s, "A", 0.0, 0.0, 0.0);
        let b = pt(&mut s, "B", 50.0, 0.0, 0.0);
        let c = pt(&mut s, "C", 10.0, 30.0, 20.0);
        let ab = s.add("a".into(), Def::Line { a, b });
        let ac = s.add("b".into(), Def::Segment { a, b: c });
        let k = pt(&mut s, "K", 20.0, 5.0, 5.0);
        s.add_constraint(CKind::Fix { p: a });
        s.add_constraint(CKind::Fix { p: b });
        s.add_constraint(CKind::Angle { a: ab, b: ac, value: 30.0 });
        s.add_constraint(CKind::AngleProj { a: ac, plane: ProjPlane::P1, value: 0.0 });
        s.add_constraint(CKind::Incident { p: k, obj: ab });
        assert!(solve(&mut s, &[]) < 1e-5);
        let mut s2 = s.clone();
        s2.add_constraint(CKind::Perp { a: ab, b: ac });
        s2.constraints.retain(|c| !matches!(c.kind, CKind::Angle { .. }));
        assert!(solve(&mut s2, &[]) < 1e-5);
    }

    #[test]
    fn infeasible_drag_keeps_constraints() {
        let mut s = Scene::demo_constraints();
        solve(&mut s, &[]);
        let b = s.objects.iter().find(|o| o.name == "B").unwrap().id;
        if let Def::Point { p } = &mut s.get_mut(b).unwrap().def {
            p.x = 0.0;
            p.z = 120.0;
        }
        let err = solve(&mut s, &[(b, [true, false, true])]);
        assert!(err < 1e-5, "err {err}");
    }

    #[test]
    fn demo_constraints_solve() {
        let mut s = Scene::demo_constraints();
        let err = solve(&mut s, &[]);
        assert!(err < 1e-5, "err {err}");
    }
}
