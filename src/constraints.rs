//! Ограничения эпюра и численный решатель.
//!
//! Каждое ограничение относится к **конкретной проекции** (полю эпюра π₁, π₂
//! или π₃) и связывает плоские проекции объектов: например, A₂B₂ ∥ C₂D₂,
//! |A₁B₁| = 40, K₂ ∈ a₂, A₂B₂ горизонтальна. Пространственные объекты при этом
//! перестраиваются так, чтобы их проекции удовлетворяли ограничениям.
//!
//! Неизвестные — координаты свободных точек (заданных координатами).
//! Решатель — метод Левенберга–Марквардта с конечно-разностным якобианом:
//! минимизирует сумму квадратов невязок, а демпфирование даёт решения с
//! наименьшим смещением точек относительно текущего положения.

use crate::geom::*;
use crate::scene::{Def, Geo, Id, Kind, RotPlane, Scene, fmt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CKind {
    /// Точка закреплена (не двигается решателем).
    Fix { p: Id },
    /// Совпадение: проекции двух точек совпадают, либо проекция точки лежит
    /// на проекции прямой (`a` — точка, `b` — точка или прямая).
    Coincident { a: Id, b: Id },
    /// Проекции прямых параллельны.
    Parallel { a: Id, b: Id },
    /// Проекции прямых перпендикулярны.
    Perp { a: Id, b: Id },
    /// Проекция прямой ∥ (или ⊥, `perp`) прямой, проведённой через проекции двух точек.
    DirPts { line: Id, p: Id, q: Id, perp: bool },
    /// Проекция прямой (или пары точек) горизонтальна — параллельна оси поля.
    Horizontal { a: Id, b: Option<Id> },
    /// Проекция прямой (или пары точек) вертикальна — по линии связи.
    Vertical { a: Id, b: Option<Id> },
    /// Проекции двух отрезков равной длины.
    Equal { a: Id, b: Id },
    /// Расстояние между проекциями: точка–точка или точка–прямая.
    Distance { a: Id, b: Id, value: f64 },
    /// Длина проекции отрезка.
    Length { seg: Id, value: f64 },
    /// Угол между проекциями двух прямых/отрезков, в градусах.
    Angle { a: Id, b: Id, value: f64 },
}

impl CKind {
    pub fn refs(&self) -> Vec<Id> {
        match *self {
            CKind::Fix { p } => vec![p],
            CKind::Coincident { a, b }
            | CKind::Parallel { a, b }
            | CKind::Perp { a, b }
            | CKind::Equal { a, b }
            | CKind::Distance { a, b, .. }
            | CKind::Angle { a, b, .. } => vec![a, b],
            CKind::Horizontal { a, b } | CKind::Vertical { a, b } => {
                std::iter::once(a).chain(b).collect()
            }
            CKind::Length { seg, .. } => vec![seg],
            CKind::DirPts { line, p, q, .. } => vec![line, p, q],
        }
    }
    pub fn value_mut(&mut self) -> Option<&mut f64> {
        match self {
            CKind::Distance { value, .. }
            | CKind::Length { value, .. }
            | CKind::Angle { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn value(&self) -> Option<f64> {
        self.clone().value_mut().copied()
    }
    pub fn is_angle(&self) -> bool {
        matches!(self, CKind::Angle { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Constraint {
    pub id: Id,
    pub kind: CKind,
    /// Поле эпюра, в котором действует ограничение.
    pub proj: Proj,
    pub enabled: bool,
}

/// Весовой масштаб: переводит угловые невязки (радианы) в «длину».
const L: f64 = 100.0;

type P2 = (f64, f64);

fn sub2(a: P2, b: P2) -> P2 {
    (a.0 - b.0, a.1 - b.1)
}
fn cross2(a: P2, b: P2) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn dot2(a: P2, b: P2) -> f64 {
    a.0 * b.0 + a.1 * b.1
}
fn len2(a: P2) -> f64 {
    a.0.hypot(a.1)
}
fn unit2(a: P2) -> Option<P2> {
    let l = len2(a);
    (l > 1e-9).then(|| (a.0 / l, a.1 / l))
}

/// Проекция прямой/отрезка на поле: (начало, конец, направлен ли — отрезок).
fn proj_linear(g: &Geo, pr: Proj) -> Option<(P2, P2, bool)> {
    match g {
        Geo::Segment(a, b) => Some((pr.uv(*a), pr.uv(*b), true)),
        Geo::Line(l) => Some((pr.uv(l.p), pr.uv(l.p + l.d), false)),
        _ => None,
    }
}

/// Направление проекции прямой (единичное). `None` — прямая проецирующая.
fn proj_dir(g: &Geo, pr: Proj) -> Option<(P2, bool)> {
    let (a, b, directed) = proj_linear(g, pr)?;
    Some((unit2(sub2(b, a))?, directed))
}

fn proj_point(g: &Geo, pr: Proj) -> Option<P2> {
    g.as_point().map(|p| pr.uv(p))
}

/// Расстояние от проекции точки до проекции прямой (со знаком).
fn point_line_dist(p: P2, g: &Geo, pr: Proj) -> Option<f64> {
    let (a, b, _) = proj_linear(g, pr)?;
    let d = unit2(sub2(b, a))?;
    Some(cross2(sub2(p, a), d))
}

/// Измеренное значение размера в поле `pr` (мм или градусы).
pub fn measure(kind: &CKind, pr: Proj, geo: &HashMap<Id, Geo>) -> Option<f64> {
    let g = |id: Id| geo.get(&id);
    match *kind {
        CKind::Distance { a, b, .. } => {
            let (ga, gb) = (g(a)?, g(b)?);
            match (proj_point(ga, pr), proj_point(gb, pr)) {
                (Some(p), Some(q)) => Some(len2(sub2(p, q))),
                (Some(p), None) => point_line_dist(p, gb, pr).map(f64::abs),
                (None, Some(q)) => point_line_dist(q, ga, pr).map(f64::abs),
                _ => None,
            }
        }
        CKind::Length { seg, .. } => {
            let (a, b, _) = proj_linear(g(seg)?, pr)?;
            Some(len2(sub2(b, a)))
        }
        CKind::Angle { a, b, .. } => {
            let (da, oa) = proj_dir(g(a)?, pr)?;
            let (db, ob) = proj_dir(g(b)?, pr)?;
            let c = cross2(da, db).abs();
            let d = dot2(da, db);
            Some(if oa && ob { c.atan2(d) } else { c.atan2(d.abs()) }.to_degrees())
        }
        _ => None,
    }
}

/// Невязки ограничения (в единицах длины). `None` — геометрия не определена.
pub fn residuals(c: &Constraint, geo: &HashMap<Id, Geo>) -> Option<Vec<f64>> {
    let g = |id: Id| geo.get(&id);
    let pr = c.proj;
    Some(match c.kind {
        CKind::Fix { .. } => vec![],
        CKind::Coincident { a, b } => {
            let p = proj_point(g(a)?, pr)?;
            let gb = g(b)?;
            match proj_point(gb, pr) {
                Some(q) => vec![p.0 - q.0, p.1 - q.1],
                None => vec![point_line_dist(p, gb, pr)?],
            }
        }
        CKind::Parallel { a, b } => {
            let (da, _) = proj_dir(g(a)?, pr)?;
            let (db, _) = proj_dir(g(b)?, pr)?;
            vec![cross2(da, db) * L]
        }
        CKind::DirPts { line, p, q, perp } => {
            let (da, _) = proj_dir(g(line)?, pr)?;
            // направление p→q без нормировки на малых длинах: при совпавших проекциях
            // точек невязка плавно уходит в 0, а не становится неопределённой
            let v = sub2(proj_point(g(q)?, pr)?, proj_point(g(p)?, pr)?);
            let k = len2(v).max(1.0);
            vec![if perp { dot2(da, v) } else { cross2(da, v) } / k * L]
        }
        CKind::Perp { a, b } => {
            let (da, _) = proj_dir(g(a)?, pr)?;
            let (db, _) = proj_dir(g(b)?, pr)?;
            vec![dot2(da, db) * L]
        }
        CKind::Horizontal { a, b } | CKind::Vertical { a, b } => {
            let comp = |v: P2| if matches!(c.kind, CKind::Horizontal { .. }) { v.1 } else { v.0 };
            match b {
                Some(b) => {
                    let (p, q) = (proj_point(g(a)?, pr)?, proj_point(g(b)?, pr)?);
                    vec![comp(sub2(p, q))]
                }
                None => vec![comp(proj_dir(g(a)?, pr)?.0) * L],
            }
        }
        CKind::Equal { a, b } => {
            let (a0, a1, _) = proj_linear(g(a)?, pr)?;
            let (b0, b1, _) = proj_linear(g(b)?, pr)?;
            vec![len2(sub2(a1, a0)) - len2(sub2(b1, b0))]
        }
        CKind::Distance { value, .. } | CKind::Length { value, .. } => {
            vec![measure(&c.kind, pr, geo)? - value]
        }
        CKind::Angle { value, .. } => {
            vec![(measure(&c.kind, pr, geo)? - value).to_radians() * L]
        }
    })
}

/// Число невязок ограничения (постоянно для решателя).
fn residual_count(kind: &CKind, scene: &Scene) -> usize {
    match *kind {
        CKind::Fix { .. } => 0,
        CKind::Coincident { b, .. } if scene.get(b).is_some_and(|o| o.def.kind() == Kind::Point) => 2,
        _ => 1,
    }
}

/// Максимальная невязка (для индикации «выполнено / нет»).
pub fn error(c: &Constraint, geo: &HashMap<Id, Geo>) -> Option<f64> {
    residuals(c, geo).map(|r| r.iter().fold(0.0f64, |m, x| m.max(x.abs())))
}

pub const SATISFIED: f64 = 1e-3;

/// Наибольшая невязка включённых ограничений сцены (без пересчёта решателем).
pub fn max_error(scene: &Scene) -> f64 {
    let geo = scene.evaluate();
    scene
        .constraints
        .iter()
        .filter(|c| c.enabled)
        .filter_map(|c| error(c, &geo))
        .fold(0.0, f64::max)
}

/// Совместна ли система ограничений: решаем копию сцены.
/// Возвращает решённую копию, если все ограничения удалось выполнить.
pub fn try_solve(scene: &Scene) -> Option<Scene> {
    try_solve_keeping(scene, &[])
}

/// То же, но объекты `keep` решатель старается не двигать (двигается остальное).
pub fn try_solve_keeping(scene: &Scene, keep: &[(Id, [bool; 3])]) -> Option<Scene> {
    let mut s = scene.clone();
    solve_weighted(&mut s, keep, 1.0);
    if max_error(&s) <= SATISFIED {
        return Some(s);
    }
    if keep.is_empty() {
        return None;
    }
    // удержание мешает — решаем без него
    let mut s = scene.clone();
    solve(&mut s, &[]);
    (max_error(&s) <= SATISFIED).then_some(s)
}

/// Ограничения, конфликтующие с `subject`: отключение любого из них делает
/// систему снова совместной. Проверяются только ограничения, связанные с
/// `subject` общими свободными точками (через цепочки ограничений).
pub fn conflict_set(scene: &Scene, subject: Id) -> Vec<Id> {
    let points = |c: &Constraint| -> HashSet<Id> {
        let mut set: HashSet<Id> = c.kind.refs().into_iter().collect();
        for o in scene.objects.iter().rev() {
            if set.contains(&o.id) {
                set.extend(o.def.deps());
            }
        }
        set
    };
    let Some(subj) = scene.constraints.iter().find(|c| c.id == subject) else {
        return Vec::new();
    };
    // связная компонента по общим объектам
    let mut reach = points(subj);
    let mut related: Vec<Id> = Vec::new();
    loop {
        let mut grew = false;
        for c in scene.constraints.iter().filter(|c| c.enabled && c.id != subject) {
            if related.contains(&c.id) {
                continue;
            }
            let pts = points(c);
            if !pts.is_disjoint(&reach) {
                reach.extend(pts);
                related.push(c.id);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    related
        .into_iter()
        .filter(|&cid| {
            let mut s = scene.clone();
            if let Some(c) = s.constraints.iter_mut().find(|c| c.id == cid) {
                c.enabled = false;
            }
            try_solve(&s).is_some()
        })
        .collect()
}

/// Такое же ограничение (вид, объекты, поле) уже есть.
pub fn duplicate(scene: &Scene, kind: &CKind, proj: Proj) -> Option<Id> {
    let key = |k: &CKind| {
        let mut r = k.refs();
        r.sort();
        (std::mem::discriminant(k), r)
    };
    let kk = key(kind);
    scene
        .constraints
        .iter()
        .find(|c| key(&c.kind) == kk && (c.proj == proj || matches!(kind, CKind::Fix { .. })))
        .map(|c| c.id)
}

/// Текстовое описание ограничения с обозначениями проекций (A₂B₂ ∥ C₂D₂).
pub fn describe(c: &Constraint, scene: &Scene) -> String {
    let i = c.proj.index();
    let n = |id: Id| {
        let name = scene.get(id).map(|o| o.name.clone()).unwrap_or("?".into());
        proj_name(&name, i)
    };
    match c.kind {
        CKind::Fix { p } => format!("{} закреплена", scene.get(p).map(|o| o.name.as_str()).unwrap_or("?")),
        CKind::Coincident { a, b } => {
            let is_point = scene.get(b).is_some_and(|o| o.def.kind() == Kind::Point);
            format!("{} {} {}", n(a), if is_point { "≡" } else { "∈" }, n(b))
        }
        CKind::Parallel { a, b } => format!("{} ∥ {}", n(a), n(b)),
        CKind::Perp { a, b } => format!("{} ⊥ {}", n(a), n(b)),
        CKind::DirPts { line, p, q, perp } => {
            format!("{} {} {}{}", n(line), if perp { "⊥" } else { "∥" }, n(p), n(q))
        }
        CKind::Horizontal { a, b } => match b {
            Some(b) => format!("{}{} — горизонтально", n(a), n(b)),
            None => format!("{} — горизонтально", n(a)),
        },
        CKind::Vertical { a, b } => match b {
            Some(b) => format!("{}{} — вертикально", n(a), n(b)),
            None => format!("{} — вертикально", n(a)),
        },
        CKind::Equal { a, b } => format!("|{}| = |{}|", n(a), n(b)),
        CKind::Distance { a, b, value } => format!("|{}, {}| = {}", n(a), n(b), fmt(value)),
        CKind::Length { seg, value } => format!("|{}| = {}", n(seg), fmt(value)),
        CKind::Angle { a, b, value } => format!("∠({}, {}) = {}°", n(a), n(b), fmt(value)),
    }
}

/// Имя проекции: «A» → «A″», «AB» → «A″B″» (штрихи у каждой заглавной буквы
/// имени из букв), иначе «a″».
pub fn proj_name(name: &str, idx: u8) -> String {
    crate::common::sub(name, idx)
}

/// Короткий значок ограничения для подписи на чертеже.
pub fn glyph(kind: &CKind) -> String {
    match *kind {
        CKind::Fix { .. } => "⚓".into(),
        CKind::Coincident { .. } => "∈".into(),
        CKind::Parallel { .. } => "∥".into(),
        CKind::Perp { .. } => "⊥".into(),
        CKind::DirPts { perp, .. } => if perp { "⊥" } else { "∥" }.into(),
        CKind::Horizontal { .. } => "═".into(),
        CKind::Vertical { .. } => "‖".into(),
        CKind::Equal { .. } => "=".into(),
        CKind::Distance { value, .. } | CKind::Length { value, .. } => fmt(value),
        CKind::Angle { value, .. } => format!("{}°", fmt(value)),
    }
}

/// Проверка допустимости аргументов перед созданием.
pub fn validate(kind: &CKind, scene: &Scene) -> Result<(), String> {
    let k = |id: Id| scene.get(id).map(|o| o.def.kind());
    let pt = |id: Id| k(id) == Some(Kind::Point);
    let lin = |id: Id| k(id) == Some(Kind::Linear);
    let seg = |id: Id| matches!(scene.get(id).map(|o| &o.def), Some(Def::Segment { .. }));
    let (ok, msg) = match *kind {
        CKind::Fix { p } => (
            matches!(scene.get(p).map(|o| &o.def), Some(Def::Point { .. })),
            "Закрепить можно только точку, заданную координатами",
        ),
        CKind::Coincident { a, b } => (pt(a) && (pt(b) || lin(b)), "Нужны точка и точка/прямая"),
        CKind::Parallel { a, b } | CKind::Perp { a, b } | CKind::Angle { a, b, .. } => {
            (lin(a) && lin(b), "Нужны две прямые или два отрезка")
        }
        CKind::Horizontal { a, b } | CKind::Vertical { a, b } => match b {
            Some(b) => (pt(a) && pt(b), "Нужны прямая или две точки"),
            None => (lin(a), "Нужны прямая или две точки"),
        },
        CKind::Equal { a, b } => (seg(a) && seg(b), "Нужны два отрезка"),
        CKind::Distance { a, b, .. } => (
            (pt(a) && (pt(b) || lin(b))) || (lin(a) && pt(b)),
            "Размер: точка–точка или точка–прямая",
        ),
        CKind::Length { seg: s, .. } => (seg(s), "Длина задаётся для отрезка"),
        CKind::DirPts { line, p, q, .. } => (lin(line) && pt(p) && pt(q) && p != q, "Нужны прямая и две разные точки"),
    };
    if !ok {
        return Err(msg.into());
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
    solve_weighted(scene, drags, 0.05)
}

/// Решение с притяжением координат `drags` к текущим значениям с весом `w`.
fn solve_weighted(scene: &mut Scene, drags: &[(Id, [bool; 3])], w: f64) -> f64 {
    let active: Vec<Constraint> = scene
        .constraints
        .iter()
        .filter(|c| c.enabled && !matches!(c.kind, CKind::Fix { .. }))
        .cloned()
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
    let mut involved: HashSet<Id> = active.iter().flat_map(|c| c.kind.refs()).collect();
    for o in scene.objects.iter().rev() {
        if involved.contains(&o.id) {
            involved.extend(o.def.deps());
        }
    }
    // способ вращения: угол поворота — тоже переменная (общая для всех точек
    // одного поворота: тот же центр, плоскость и угол); исходные точки поворота
    // удерживаются, чтобы ограничения на повёрнутые объекты меняли угол
    let mut rot_groups: Vec<(Id, RotPlane, f64, Vec<usize>)> = Vec::new();
    let mut rot_sources: HashSet<Id> = HashSet::new();
    for o in scene.objects.iter().filter(|o| involved.contains(&o.id)) {
        if let Def::PointRot { p, c, plane, angle } = o.def {
            let mut src: HashSet<Id> = [p, c].into_iter().collect();
            for x in scene.objects.iter().rev() {
                if src.contains(&x.id) {
                    src.extend(x.def.deps());
                }
            }
            rot_sources.extend(src);
            if !rot_groups.iter().any(|g| g.0 == c && g.1 == plane && (g.2 - angle).abs() < 1e-12) {
                let members = scene
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| matches!(x.def, Def::PointRot { c: c2, plane: p2, angle: a2, .. }
                        if c2 == c && p2 == plane && (a2 - angle).abs() < 1e-12))
                    .map(|(i, _)| i)
                    .collect();
                rot_groups.push((c, plane, angle, members));
            }
        }
    }
    let mut vars: Vec<Var> = Vec::new();
    let mut pulls: Vec<(usize, f64, f64)> = Vec::new();
    for (i, o) in scene.objects.iter().enumerate() {
        let Def::Point { p } = o.def else { continue };
        if !involved.contains(&o.id) || fixed.contains(&o.id) {
            continue;
        }
        let drag = drags.iter().find(|l| l.0 == o.id).map(|l| l.1).unwrap_or([false; 3]);
        for (c, dragged) in drag.into_iter().enumerate() {
            if dragged {
                pulls.push((vars.len(), p.get(c), w));
            } else if rot_sources.contains(&o.id) {
                pulls.push((vars.len(), p.get(c), 1.0));
            }
            vars.push(Var::Coord(i, c));
        }
    }
    for g in rot_groups {
        vars.push(Var::Angle(g.3));
    }
    if vars.is_empty() {
        let geo = scene.evaluate();
        return active
            .iter()
            .filter_map(|k| error(k, &geo))
            .fold(0.0, f64::max);
    }
    if !pulls.is_empty() {
        // 1) ограничения + притяжение к положению курсора / удерживаемым точкам
        lm(scene, &vars, &active, &pulls);
    }
    // 2) только ограничения, с наименьшим смещением от найденного положения
    let err = lm(scene, &vars, &active, &[]);
    // угол поворота — в пределах (−180°, 180°]
    for v in &vars {
        if let Var::Angle(members) = v {
            for i in members {
                if let Def::PointRot { angle, .. } = &mut scene.objects[*i].def {
                    let a = angle.rem_euclid(360.0);
                    *angle = if a > 180.0 { a - 360.0 } else { a };
                }
            }
        }
    }
    err
}

/// Переменная решателя: координата свободной точки или угол поворота
/// (общий для перечисленных объектов `PointRot`).
enum Var {
    Coord(usize, usize),
    Angle(Vec<usize>),
}

/// Метод Левенберга–Марквардта. Возвращает наибольшую невязку ограничений.
fn lm(scene: &mut Scene, vars: &[Var], active: &[Constraint], pulls: &[(usize, f64, f64)]) -> f64 {
    let set = |s: &mut Scene, x: &[f64]| {
        for (k, v) in vars.iter().enumerate() {
            match v {
                Var::Coord(i, c) => {
                    if let Def::Point { p } = &mut s.objects[*i].def {
                        match c {
                            0 => p.x = x[k],
                            1 => p.y = x[k],
                            _ => p.z = x[k],
                        }
                    }
                }
                Var::Angle(members) => {
                    for i in members {
                        if let Def::PointRot { angle, .. } = &mut s.objects[*i].def {
                            *angle = x[k];
                        }
                    }
                }
            }
        }
    };
    // невязки: (все, только ограничения)
    let eval = |s: &Scene, x: &[f64]| -> Option<(Vec<f64>, usize)> {
        let geo = s.evaluate();
        let mut r = Vec::new();
        for k in active {
            // неопределённое ограничение (вырожденная проекция) не должно
            // останавливать решение остальных
            match residuals(k, &geo) {
                Some(v) => r.extend(v),
                None => r.extend(std::iter::repeat_n(0.0, residual_count(&k.kind, s))),
            }
        }
        let nc = r.len();
        for &(k, t, w) in pulls {
            r.push(w * (x[k] - t));
        }
        Some((r, nc))
    };
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let max_c = |r: &[f64], nc: usize| r[..nc].iter().fold(0.0f64, |a, b| a.max(b.abs()));

    let mut x: Vec<f64> = vars
        .iter()
        .map(|v| match v {
            Var::Coord(i, c) => match scene.objects[*i].def {
                Def::Point { p } => p.get(*c),
                _ => 0.0,
            },
            Var::Angle(m) => match m.first().map(|i| &scene.objects[*i].def) {
                Some(Def::PointRot { angle, .. }) => *angle,
                _ => 0.0,
            },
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

/// Опорная точка (в пространстве) для подписи ограничения на эпюре.
pub fn anchor(kind: &CKind, geo: &HashMap<Id, Geo>, bx: &Aabb) -> Option<V3> {
    let refs = kind.refs();
    let target = refs[0];
    Some(match geo.get(&target)? {
        Geo::Point(p) => match refs.get(1).and_then(|b| geo.get(b)).and_then(|g| g.as_point()) {
            Some(q) => (*p + q) * 0.5,
            None => *p,
        },
        Geo::Segment(a, b) => (*a + *b) * 0.5,
        Geo::Line(l) => {
            let (a, b) = bx.clip_line(*l)?;
            a + (b - a) * 0.35
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn conflict_detected() {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(0.0, 0.0, 0.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 10.0, 5.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(0.0, 20.0, 0.0) });
        let d = s.add("D".into(), Def::Point { p: V3::new(25.0, 40.0, 10.0) });
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let cd = s.add("CD".into(), Def::Segment { a: c, b: d });
        let par = s.add_constraint(CKind::Parallel { a: ab, b: cd }, Proj::H);
        assert!(try_solve(&s).is_some());
        let perp = s.add_constraint(CKind::Perp { a: ab, b: cd }, Proj::H);
        assert!(try_solve(&s).is_none());
        assert_eq!(conflict_set(&s, perp), vec![par]);
        // в другом поле — не конфликтует
        s.constraints.retain(|c| c.id != perp);
        s.add_constraint(CKind::Perp { a: ab, b: cd }, Proj::V);
        assert!(try_solve(&s).is_some());
        assert!(duplicate(&s, &CKind::Parallel { a: cd, b: ab }, Proj::H).is_some());
    }

    #[test]
    fn parallel_to_two_points() {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(0.0, 0.0, 0.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 10.0, 5.0) });
        let d = s.add("D".into(), Def::Point { p: V3::new(25.0, 40.0, 10.0) });
        let e = s.add("E".into(), Def::Point { p: V3::new(60.0, 5.0, 30.0) });
        let ab = s.add("AB".into(), Def::Segment { a, b });
        for perp in [false, true] {
            s.constraints.clear();
            s.add_constraint(CKind::Fix { p: a }, Proj::V);
            s.add_constraint(CKind::Fix { p: d }, Proj::V);
            s.add_constraint(CKind::Fix { p: e }, Proj::V);
            s.add_constraint(CKind::DirPts { line: ab, p: d, q: e, perp }, Proj::V);
            solve(&mut s, &[]);
            assert!(max_error(&s) <= SATISFIED, "perp = {perp}");
        }
    }

    use super::*;

    fn pt(s: &mut Scene, n: &str, x: f64, y: f64, z: f64) -> Id {
        s.add(n.into(), Def::Point { p: V3::new(x, y, z) })
    }

    fn check(s: &Scene) -> f64 {
        let g = s.evaluate();
        s.constraints.iter().filter_map(|c| error(c, &g)).fold(0.0, f64::max)
    }

    #[test]
    fn frontal_projection_constraints() {
        let mut s = Scene::default();
        let a = pt(&mut s, "A", 80.0, 10.0, 10.0);
        let b = pt(&mut s, "B", 30.0, 20.0, 40.0);
        let c = pt(&mut s, "C", 70.0, 40.0, 0.0);
        let d = pt(&mut s, "D", 20.0, 45.0, 30.0);
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let cd = s.add("CD".into(), Def::Segment { a: c, b: d });
        s.add_constraint(CKind::Fix { p: a }, Proj::V);
        s.add_constraint(CKind::Fix { p: b }, Proj::V);
        s.add_constraint(CKind::Parallel { a: ab, b: cd }, Proj::V);
        s.add_constraint(CKind::Length { seg: cd, value: 25.0 }, Proj::V);
        s.add_constraint(CKind::Horizontal { a: cd, b: None }, Proj::H);
        let err = solve(&mut s, &[]);
        assert!(err < 1e-6 && check(&s) < 1e-6, "err {err}");
        let g = s.evaluate();
        let (pc, pd) = (g[&c].as_point().unwrap(), g[&d].as_point().unwrap());
        // C₁D₁ горизонтальна ⇒ y одинаковы (CD — фронталь)
        assert!((pc.y - pd.y).abs() < 1e-6);
        assert!(((pd.x - pc.x).hypot(pd.z - pc.z) - 25.0).abs() < 1e-6);
    }

    #[test]
    fn angle_coincident_equal() {
        let mut s = Scene::default();
        let a = pt(&mut s, "A", 0.0, 0.0, 0.0);
        let b = pt(&mut s, "B", 50.0, 10.0, 5.0);
        let c = pt(&mut s, "C", 10.0, 30.0, 20.0);
        let ab = s.add("a".into(), Def::Line { a, b });
        let ac = s.add("AC".into(), Def::Segment { a, b: c });
        let ab2 = s.add("AB".into(), Def::Segment { a, b });
        let k = pt(&mut s, "K", 20.0, 5.0, 5.0);
        s.add_constraint(CKind::Fix { p: a }, Proj::H);
        s.add_constraint(CKind::Fix { p: b }, Proj::H);
        s.add_constraint(CKind::Angle { a: ab, b: ac, value: 30.0 }, Proj::H);
        s.add_constraint(CKind::Equal { a: ac, b: ab2 }, Proj::V);
        s.add_constraint(CKind::Coincident { a: k, b: ab }, Proj::H);
        s.add_constraint(CKind::Coincident { a: k, b: ab }, Proj::V);
        assert!(solve(&mut s, &[]) < 1e-5);
        assert!(check(&s) < 1e-5);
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

    #[test]
    fn names() {
        assert_eq!(proj_name("AB", 2), "A″B″");
        assert_eq!(proj_name("a", 1), "a′");
        assert_eq!(proj_name("K", 4), "Kᴵⱽ");
    }
}
