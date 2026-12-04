//! Учебные задания с автоматической проверкой.
//!
//! Задание — исходные данные (сцена), условие и подсказка. Ответ проверяется
//! по геометрии построенного, а не по способу построения: подходит любой
//! объект, совпадающий с правильным ответом (точка, прямая, кривая, отрезок
//! натуральной величины на эпюре, развёртка нужной площади). Правильный ответ
//! вычисляется по текущему положению исходных объектов, поэтому их можно
//! передвигать.

use crate::geom::*;
use crate::scene::{Axis, Def, Geo, Id, ProjKind, Scene};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Отрезок на плоскости развёртки.
pub type Seg2 = ((f64, f64), (f64, f64));

/// Что должно быть построено.
#[derive(Clone, Debug)]
pub enum Expect {
    /// Точка.
    Point(V3),
    /// Прямая (или её отрезок) через две точки.
    Line(V3, V3),
    /// Отрезок на эпюре данной длины (натуральная величина).
    Length(f64),
    /// Кривая (ломаная), например сечение.
    Curve(Vec<V3>),
    /// Развёртка данной площади.
    Area(f64),
    /// Плоскость.
    Plane(Plane3),
    /// Построение на эпюре (отрезки в координатах эпюра), например натуральный вид сечения.
    Flat(Vec<Seg2>),
    /// Объект такого вида не проверяется.
    Unsupported,
}

/// Ответ задания по текущей геометрии: подписи и ожидаемые объекты.
pub type AnswerFn = fn(&Scene, &HashMap<Id, Geo>) -> Vec<(String, Expect)>;

pub struct Task {
    pub title: &'static str,
    pub text: &'static str,
    pub hint: &'static str,
    pub build: fn() -> Scene,
    /// Ответ по текущей геометрии: подпись и ожидаемый объект.
    pub answer: AnswerFn,
}

fn by_name(s: &Scene, g: &HashMap<Id, Geo>, name: &str) -> Option<Geo> {
    s.objects.iter().find(|o| o.name == name).and_then(|o| g.get(&o.id).cloned())
}

fn pt(s: &Scene, g: &HashMap<Id, Geo>, name: &str) -> V3 {
    by_name(s, g, name).and_then(|x| x.as_point()).unwrap_or(V3::ZERO)
}

fn plane3(s: &Scene, g: &HashMap<Id, Geo>, a: &str, b: &str, c: &str) -> Option<Plane3> {
    Plane3::from_points(pt(s, g, a), pt(s, g, b), pt(s, g, c))
}

fn hide(s: &mut Scene, id: Id) {
    if let Some(o) = s.get_mut(id) {
        o.visible = false;
    }
}

fn line_plane() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(95.0, 10.0, 15.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(55.0, 60.0, 65.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(15.0, 15.0, 25.0) });
    s.add("α".into(), Def::Plane3P { a, b, c });
    let d = s.add("D".into(), Def::Point { p: V3::new(90.0, 55.0, 55.0) });
    let e = s.add("E".into(), Def::Point { p: V3::new(25.0, 15.0, 10.0) });
    s.add("d".into(), Def::Segment { a: d, b: e });
    s
}

fn true_length() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(90.0, 15.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 50.0, 45.0) });
    s.add("AB".into(), Def::Segment { a, b });
    s
}

fn two_planes() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(110.0, 10.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(70.0, 65.0, 60.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(30.0, 20.0, 20.0) });
    s.add("α".into(), Def::Plane3P { a, b, c });
    let d = s.add("D".into(), Def::Point { p: V3::new(100.0, 60.0, 15.0) });
    let e = s.add("E".into(), Def::Point { p: V3::new(85.0, 10.0, 65.0) });
    let f = s.add("F".into(), Def::Point { p: V3::new(25.0, 50.0, 50.0) });
    let pl = s.add("β".into(), Def::Plane3P { a: d, b: e, c: f });
    if let Some(o) = s.get_mut(pl) {
        o.color = [38, 139, 210];
    }
    s
}

/// Координаты x и y точки K задания «точка в плоскости».
const K_XY: (f64, f64) = (60.0, 30.0);

fn point_in_plane() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 10.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(70.0, 55.0, 55.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(20.0, 20.0, 30.0) });
    s.add("α".into(), Def::Plane3P { a, b, c });
    s
}

fn cone_section() -> Scene {
    let mut s = Scene::default();
    let n = s.add("N".into(), Def::Point { p: V3::new(70.0, 40.0, 0.0) });
    let k = s.add("k".into(), Def::Circle { c: n, axis: Axis::Z, r: 30.0 });
    let sp = s.add("S".into(), Def::Point { p: V3::new(70.0, 40.0, 70.0) });
    s.add("Λ".into(), Def::SurfCone { dir: k, apex: sp });
    let a = s.add("1".into(), Def::Point { p: V3::new(120.0, 40.0, 12.0) });
    let b = s.add("2".into(), Def::Point { p: V3::new(20.0, 40.0, 50.0) });
    let ab = s.add("a".into(), Def::Segment { a, b });
    hide(&mut s, ab);
    s.add("α".into(), Def::PlaneProj { kind: ProjKind::Frontal, line: ab });
    s
}

fn sphere_line() -> Scene {
    let mut s = Scene::default();
    let o = s.add("O₁".into(), Def::Point { p: V3::new(70.0, 40.0, 40.0) });
    s.add("Σ".into(), Def::Sphere { c: o, r: 30.0 });
    let d = s.add("D".into(), Def::Point { p: V3::new(120.0, 20.0, 15.0) });
    let e = s.add("E".into(), Def::Point { p: V3::new(25.0, 60.0, 60.0) });
    s.add("d".into(), Def::Segment { a: d, b: e });
    s
}

fn pyramid_unfold() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 10.0, 0.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(40.0, 15.0, 0.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(75.0, 60.0, 0.0) });
    let sp = s.add("S".into(), Def::Point { p: V3::new(70.0, 30.0, 60.0) });
    s.add("Φ".into(), Def::Pyramid { base: vec![a, b, c], apex: sp });
    s
}

pub const TASKS: [Task; 7] = [
    Task {
        title: "Пересечение прямой с плоскостью",
        text: "Постройте точку K пересечения прямой d с плоскостью α(ABC) и определите видимость прямой.",
        hint: "Заключите d во вспомогательную проецирующую плоскость (инструмент «Проецирующая плоскость»), \
               постройте линию пересечения её с α и найдите, где эта линия пересекает d. \
               Можно и сразу инструментом «Пересечение прямой и плоскости».",
        build: line_plane,
        answer: |s, g| {
            let (d, e) = (pt(s, g, "D"), pt(s, g, "E"));
            plane3(s, g, "A", "B", "C")
                .and_then(|pl| intersect_line_plane(Line3 { p: d, d: e - d }, pl))
                .map(|k| vec![("точка K = d ∩ α".to_string(), Expect::Point(k))])
                .unwrap_or_default()
        },
    },
    Task {
        title: "Натуральная величина отрезка",
        text: "Определите натуральную величину отрезка AB на эпюре.",
        hint: "Инструмент «Прямоугольный треугольник»: катеты — проекция отрезка и разность \
               координат концов, гипотенуза — натуральная величина. Другой способ — замена \
               плоскостей проекций: дополнительная плоскость ∥ AB.",
        build: true_length,
        answer: |s, g| vec![("натуральная величина |AB|".into(), Expect::Length((pt(s, g, "B") - pt(s, g, "A")).len()))],
    },
    Task {
        title: "Линия пересечения двух плоскостей",
        text: "Постройте линию пересечения плоскостей α(ABC) и β(DEF).",
        hint: "Найдите две точки, общие для обеих плоскостей: например, точки пересечения \
               сторон одного треугольника с другой плоскостью (способ вспомогательных \
               проецирующих плоскостей). Или инструмент «Линия пересечения плоскостей».",
        build: two_planes,
        answer: |s, g| {
            match (plane3(s, g, "A", "B", "C"), plane3(s, g, "D", "E", "F")) {
                (Some(a), Some(b)) => intersect_planes(a, b)
                    .map(|l| vec![("прямая α ∩ β".to_string(), Expect::Line(l.p, l.p + l.d * 50.0))])
                    .unwrap_or_default(),
                _ => vec![],
            }
        },
    },
    Task {
        title: "Точка в плоскости",
        text: "Точка K(60; 30; z) принадлежит плоскости α(ABC). Постройте её проекции K′ и K″.",
        hint: "Через K′ проведите в горизонтальной проекции прямую плоскости (например, \
               горизонталь или прямую через вершину), постройте её фронтальную проекцию по \
               точкам на сторонах треугольника — K″ лежит на ней на линии связи.",
        build: point_in_plane,
        answer: |s, g| {
            let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
            let l = Line3 { p: V3::new(K_XY.0, K_XY.1, 0.0), d: V3::Z };
            intersect_line_plane(l, pl).map(|k| vec![("точка K ∈ α".to_string(), Expect::Point(k))]).unwrap_or_default()
        },
    },
    Task {
        title: "Сечение конуса плоскостью",
        text: "Постройте сечение конуса Λ фронтально-проецирующей плоскостью α.",
        hint: "Фронтальная проекция сечения лежит на следе α. Горизонтальную проекцию \
               постройте по точкам с помощью горизонтальных плоскостей уровня (параллели \
               конуса). Инструмент «Сечение поверхности плоскостью» строит сечение сразу.",
        build: cone_section,
        answer: |s, g| {
            let (Some(surf), Some(Geo::Plane(pl, _))) = (by_name(s, g, "Λ"), by_name(s, g, "α")) else { return vec![] };
            let Some(tris) = crate::sections::solid_tris(&surf) else { return vec![] };
            let parts = crate::sections::slice(&tris, pl);
            let pts: Vec<V3> = parts.into_iter().flat_map(|p| p.0).collect();
            if pts.is_empty() { vec![] } else { vec![("сечение Λ ∩ α".into(), Expect::Curve(pts))] }
        },
    },
    Task {
        title: "Пересечение прямой со сферой",
        text: "Постройте точки M и N пересечения прямой d со сферой Σ.",
        hint: "Заключите d в проецирующую плоскость: она рассечёт сферу по окружности. \
               Натуральную величину этой окружности и прямой получите заменой плоскостей \
               проекций. Инструмент «Пересечение прямой с поверхностью» строит точки сразу.",
        build: sphere_line,
        answer: |s, g| {
            let (d, e, c) = (pt(s, g, "D"), pt(s, g, "E"), pt(s, g, "O₁"));
            let r = s
                .objects
                .iter()
                .find_map(|o| match o.def {
                    Def::Sphere { r, .. } if o.name == "Σ" => Some(r),
                    _ => None,
                })
                .unwrap_or(30.0);
            let u = (e - d).normalized();
            let w = d - c;
            let b = u.dot(w);
            let disc = b * b - (w.dot(w) - r * r);
            if disc < 0.0 {
                return vec![];
            }
            let q = disc.sqrt();
            vec![
                ("первая точка".into(), Expect::Point(d + u * (-b - q))),
                ("вторая точка".into(), Expect::Point(d + u * (-b + q))),
            ]
        },
    },
    Task {
        title: "Развёртка пирамиды",
        text: "Постройте полную развёртку пирамиды Φ (боковые грани и основание).",
        hint: "Определите натуральные величины рёбер (прямоугольным треугольником или \
               вращением) и постройте грани по трём сторонам. Инструмент «Развёртка» строит \
               развёртку сразу.",
        build: pyramid_unfold,
        answer: |s, g| match by_name(s, g, "Φ") {
            Some(Geo::Poly(pg)) => {
                let a: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() * 0.5).sum();
                vec![("развёртка полной поверхности".into(), Expect::Area(a))]
            }
            _ => vec![],
        },
    },
];

/// Расстояние от точки до ломаной.
fn dist_poly(p: V3, pts: &[V3]) -> f64 {
    let mut best = f64::INFINITY;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = b - a;
        let t = if d.dot(d) < 1e-12 { 0.0 } else { ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) };
        best = best.min((a + d * t - p).len());
    }
    if pts.len() == 1 {
        best = (pts[0] - p).len();
    }
    best
}

/// Совпадает ли объект с ожидаемым ответом.
fn matches(e: &Expect, g: &Geo, tol: f64) -> bool {
    match (e, g) {
        (Expect::Point(p), Geo::Point(q)) => (*p - *q).len() < tol,
        (Expect::Line(a, b), Geo::Segment(p, q)) | (Expect::Line(a, b), Geo::Line(Line3 { p, d: q })) => {
            let (p0, dir) = match g {
                Geo::Line(l) => (l.p, l.d),
                _ => (*p, *q - *p),
            };
            if dir.len() < 1e-9 {
                return false;
            }
            let u = dir.normalized();
            let off = |x: V3| {
                let w = x - p0;
                (w - u * w.dot(u)).len()
            };
            off(*a) < tol && off(*b) < tol
        }
        (Expect::Length(l), Geo::Flat(segs, _)) => {
            segs.iter().any(|(a, b)| ((b.0 - a.0).hypot(b.1 - a.1) - l).abs() < tol.max(l * 0.01))
        }
        (Expect::Curve(pts), _) => {
            let parts: Vec<Vec<V3>> = match g {
                Geo::Curve(p, closed) => vec![closed_pts(p, *closed)],
                Geo::Curves(v) => v.iter().map(|(p, c)| closed_pts(p, *c)).collect(),
                _ => return false,
            };
            let near = |p: V3| parts.iter().map(|q| dist_poly(p, q)).fold(f64::INFINITY, f64::min);
            // каждая точка ответа — у построенной кривой, и наоборот
            pts.iter().all(|p| near(*p) < tol * 2.0)
                && parts.iter().flatten().all(|p| dist_poly(*p, pts) < tol * 2.0)
        }
        (Expect::Area(a), Geo::Sheet(sh)) => (sh.area() - a).abs() < a * 0.02,
        (Expect::Plane(p), Geo::Plane(q, _)) => {
            let same = p.n.cross(q.n).len() < 1e-3;
            let k = if p.n.dot(q.n) < 0.0 { -1.0 } else { 1.0 };
            same && (p.d - k * q.d).abs() < tol
        }
        (Expect::Flat(want), Geo::Flat(have, _)) => {
            let d2 = |p: (f64, f64), segs: &[Seg2]| {
                segs.iter()
                    .map(|(a, b)| {
                        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                        let l2 = dx * dx + dy * dy;
                        let t = if l2 < 1e-12 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) };
                        (a.0 + dx * t - p.0).hypot(a.1 + dy * t - p.1)
                    })
                    .fold(f64::INFINITY, f64::min)
            };
            let close = |x: &[Seg2], y: &[Seg2]| {
                x.iter().all(|(a, b)| d2(*a, y) < tol * 2.0 && d2(*b, y) < tol * 2.0 && d2(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), y) < tol * 2.0)
            };
            !want.is_empty() && close(want, have) && close(have, want)
        }
        _ => false,
    }
}

fn closed_pts(p: &[V3], closed: bool) -> Vec<V3> {
    let mut v = p.to_vec();
    if closed && !v.is_empty() {
        v.push(v[0]);
    }
    v
}

/// Итог проверки одного пункта ответа.
#[derive(Clone, Debug)]
pub struct Verdict {
    pub what: String,
    pub ok: bool,
    /// Имя объекта, совпавшего с ответом.
    pub by: Option<String>,
}

/// Проверить встроенное задание: исходные объекты (`given`) ответом не считаются.
#[cfg(test)]
pub fn check(task: &Task, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>) -> Vec<Verdict> {
    check_answers((task.answer)(s, g), s, g, given)
}

/// Сопоставить ожидаемые ответы с построенными объектами.
pub fn check_answers(ans: Vec<(String, Expect)>, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>) -> Vec<Verdict> {
    if ans.is_empty() {
        return vec![Verdict { what: "исходные данные изменены так, что у задачи нет решения".into(), ok: false, by: None }];
    }
    let tol = 1.0;
    let mut used: HashSet<Id> = HashSet::new();
    ans.into_iter()
        .map(|(what, e)| {
            if let Expect::Unsupported = e {
                return Verdict { what: format!("{what} (такой ответ не проверяется)"), ok: false, by: None };
            }
            let hit = s
                .objects
                .iter()
                .filter(|o| !given.contains(&o.id) && !used.contains(&o.id))
                .find(|o| g.get(&o.id).is_some_and(|x| matches(&e, x, tol)));
            if let Some(o) = hit {
                used.insert(o.id);
            }
            Verdict { what, ok: hit.is_some(), by: hit.map(|o| o.name.clone()) }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Задания из JSON

/// Пункт ответа в JSON: объект решения из сцены (`object`) или число/координаты.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnswerSpec {
    /// Подпись пункта («точка K = d ∩ α»).
    pub label: String,
    /// Имя объекта решения в `scene`: ответ пересчитывается по положению исходных данных.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 3]>,
    /// Прямая через две точки.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<[[f64; 3]; 2]>,
    /// Натуральная величина (отрезок на эпюре).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// Площадь развёртки.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<f64>,
}

/// Задание в JSON: сцена с решением, исходные данные и пункты ответа.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskFile {
    pub title: String,
    pub text: String,
    pub hint: String,
    /// Сцена с исходными данными и (необязательно) решением.
    pub scene: Scene,
    /// Имена исходных объектов: ученик получает их (и то, от чего они зависят).
    /// Пусто — всё, кроме объектов-ответов и зависящего от них.
    pub given: Vec<String>,
    pub answers: Vec<AnswerSpec>,
}

/// Разобрать JSON: одно задание, массив заданий или `{"tasks": [...]}`.
pub fn parse_tasks(text: &str) -> Result<Vec<TaskFile>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("не JSON: {e}"))?;
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(ref m) if m.contains_key("tasks") => match m.get("tasks") {
            Some(serde_json::Value::Array(a)) => a.clone(),
            _ => return Err("«tasks» должен быть массивом".into()),
        },
        other => vec![other],
    };
    let mut out = Vec::new();
    for (i, x) in list.into_iter().enumerate() {
        let mut t: TaskFile = serde_json::from_value(x).map_err(|e| format!("задание {}: {e}", i + 1))?;
        t.scene.migrate_plane_names();
        t.validate().map_err(|e| format!("задание {} «{}»: {e}", i + 1, t.title))?;
        out.push(t);
    }
    if out.is_empty() {
        return Err("заданий нет".into());
    }
    Ok(out)
}

fn closure(s: &Scene, start: impl IntoIterator<Item = Id>) -> HashSet<Id> {
    let mut set: HashSet<Id> = HashSet::new();
    let mut stack: Vec<Id> = start.into_iter().collect();
    while let Some(id) = stack.pop() {
        if set.insert(id)
            && let Some(o) = s.get(id)
        {
            stack.extend(o.def.deps());
        }
    }
    set
}

impl TaskFile {
    fn id_of(&self, name: &str) -> Option<Id> {
        self.scene.objects.iter().find(|o| o.name == name).map(|o| o.id)
    }

    /// Проверить согласованность: имена существуют, у пункта ответа ровно один вид.
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("нет названия (title)".into());
        }
        for n in &self.given {
            if self.id_of(n).is_none() {
                return Err(format!("исходного объекта «{n}» нет в сцене"));
            }
        }
        if self.answers.is_empty() {
            return Err("нет ответов (answers)".into());
        }
        for a in &self.answers {
            let kinds = [a.object.is_some(), a.point.is_some(), a.line.is_some(), a.length.is_some(), a.area.is_some()];
            if kinds.iter().filter(|k| **k).count() != 1 {
                return Err(format!("в ответе «{}» должно быть ровно одно из: object, point, line, length, area", a.label));
            }
            if let Some(n) = &a.object
                && self.id_of(n).is_none()
            {
                return Err(format!("объекта-ответа «{n}» нет в сцене"));
            }
        }
        Ok(())
    }

    /// Исходные объекты (с зависимостями).
    pub fn given_ids(&self) -> HashSet<Id> {
        if self.given.is_empty() {
            let ans: Vec<Id> = self.answers.iter().filter_map(|a| a.object.as_deref().and_then(|n| self.id_of(n))).collect();
            let ans_set: HashSet<Id> = ans.iter().copied().collect();
            // всё, что не зависит от ответов
            self.scene
                .objects
                .iter()
                .filter(|o| closure(&self.scene, [o.id]).is_disjoint(&ans_set))
                .map(|o| o.id)
                .collect()
        } else {
            closure(&self.scene, self.given.iter().filter_map(|n| self.id_of(n)))
        }
    }

    /// Сцена ученика: только исходные данные.
    pub fn student_scene(&self) -> Scene {
        let keep = self.given_ids();
        let mut s = self.scene.clone();
        s.objects.retain(|o| keep.contains(&o.id));
        s.constraints.retain(|c| c.kind.refs().iter().all(|id| keep.contains(id)));
        s
    }

    /// Ожидаемые ответы по текущему положению исходных данных в сцене ученика.
    pub fn answers(&self, student: &Scene) -> Vec<(String, Expect)> {
        let keep = self.given_ids();
        let mut full = self.scene.clone();
        for o in &mut full.objects {
            if keep.contains(&o.id)
                && let Some(so) = student.get(o.id)
            {
                o.def = so.def.clone();
            }
        }
        let g = full.evaluate();
        self.answers
            .iter()
            .map(|a| {
                let label = if a.label.is_empty() { a.object.clone().unwrap_or_else(|| "ответ".into()) } else { a.label.clone() };
                let e = if let Some(p) = a.point {
                    Expect::Point(V3::new(p[0], p[1], p[2]))
                } else if let Some([p, q]) = a.line {
                    Expect::Line(V3::new(p[0], p[1], p[2]), V3::new(q[0], q[1], q[2]))
                } else if let Some(l) = a.length {
                    Expect::Length(l)
                } else if let Some(ar) = a.area {
                    Expect::Area(ar)
                } else {
                    let id = a.object.as_deref().and_then(|n| self.id_of(n));
                    match id.and_then(|id| full.get(id).map(|o| (o, g.get(&id)))) {
                        Some((o, Some(geo))) => expect_of(&o.def, geo, &g),
                        _ => Expect::Unsupported,
                    }
                };
                (label, e)
            })
            .collect()
    }
}

/// Ожидаемый ответ по объекту решения.
fn expect_of(def: &Def, geo: &Geo, g: &HashMap<Id, Geo>) -> Expect {
    match geo {
        Geo::Point(p) => Expect::Point(*p),
        Geo::Segment(a, b) => Expect::Line(*a, *b),
        Geo::Line(l) => Expect::Line(l.p, l.p + l.d * 50.0),
        Geo::Curve(p, closed) => Expect::Curve(closed_pts(p, *closed)),
        Geo::Curves(v) => Expect::Curve(v.iter().flat_map(|(p, c)| closed_pts(p, *c)).collect()),
        Geo::Sheet(sh) => Expect::Area(sh.area()),
        Geo::Plane(pl, _) => Expect::Plane(*pl),
        Geo::Flat(segs, _) => match def {
            Def::TrueLen { seg, .. } => match g.get(seg) {
                Some(Geo::Segment(a, b)) => Expect::Length((*b - *a).len()),
                _ => Expect::Unsupported,
            },
            _ => Expect::Flat(segs.clone()),
        },
        _ => Expect::Unsupported,
    }
}

/// Задание из текущей сцены: исходные данные и объекты-ответы — по именам.
/// Подпись ответа: способ построения показываем, только если он опирается на
/// исходные данные, — иначе подпись выдала бы скрытый ход решения.
fn answer_label(s: &Scene, o: &crate::scene::Object, given: &[Id]) -> String {
    use crate::scene::Kind;
    let deps = o.def.deps();
    if !deps.is_empty() && deps.iter().all(|d| given.contains(d)) {
        return format!("{} — {}", o.name, s.describe(&o.def));
    }
    let what = match o.def.kind() {
        Kind::Point => "точка",
        Kind::Linear => "линия",
        Kind::Plane => "плоскость",
        Kind::Curve => "кривая",
        Kind::Surface => "поверхность",
        Kind::Aux => "плоскость проекций",
        Kind::Epure => "построение",
    };
    format!("{what} {}", o.name)
}

pub fn task_from_scene(s: &Scene, title: &str, text: &str, hint: &str, given: &[Id], answers: &[Id]) -> TaskFile {
    let name = |id: &Id| s.get(*id).map(|o| o.name.clone()).unwrap_or_default();
    TaskFile {
        title: title.into(),
        text: text.into(),
        hint: hint.into(),
        scene: s.clone(),
        given: given.iter().map(name).collect(),
        answers: answers
            .iter()
            .map(|id| AnswerSpec { label: s.get(*id).map(|o| answer_label(s, o, given)).unwrap_or_default(), object: Some(name(id)), ..Default::default() })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::ProjKind;

    fn given(s: &Scene) -> HashSet<Id> {
        s.objects.iter().map(|o| o.id).collect()
    }

    fn id(s: &Scene, n: &str) -> Id {
        s.objects.iter().find(|o| o.name == n).unwrap().id
    }

    #[test]
    fn tasks_solvable() {
        for t in &TASKS {
            let s = (t.build)();
            let g = s.evaluate();
            assert!(!(t.answer)(&s, &g).is_empty(), "{}: нет ответа", t.title);
            // без построений задача не решена
            let v = check(t, &s, &g, &given(&s));
            assert!(v.iter().all(|x| !x.ok), "{}", t.title);
        }
    }

    #[test]
    fn solved_by_tools() {
        // 1: вспомогательная плоскость и две прямые
        let t = &TASKS[0];
        let mut s = (t.build)();
        let giv = given(&s);
        let (d, a) = (id(&s, "d"), id(&s, "α"));
        let sg = s.add("Σ".into(), Def::PlaneProj { kind: ProjKind::Horizontal, line: d });
        let m = s.add("m".into(), Def::LinePP { a, b: sg });
        s.add("K".into(), Def::PointLL { a: d, b: m });
        let v = check(t, &s, &s.evaluate(), &giv);
        assert!(v[0].ok && v[0].by.as_deref() == Some("K"), "{v:?}");

        // 2: прямоугольный треугольник
        let t = &TASKS[1];
        let mut s = (t.build)();
        let giv = given(&s);
        let ab = id(&s, "AB");
        s.add("t".into(), Def::TrueLen { seg: ab, field: crate::scene::RotPlane::Main(Proj::H), flip: false });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 3: линия пересечения
        let t = &TASKS[2];
        let mut s = (t.build)();
        let giv = given(&s);
        let (a, b) = (id(&s, "α"), id(&s, "β"));
        s.add("m".into(), Def::LinePP { a, b });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 4: точка с неверной высотой не подходит, с верной — подходит
        let t = &TASKS[3];
        let mut s = (t.build)();
        let giv = given(&s);
        s.add("K".into(), Def::Point { p: V3::new(K_XY.0, K_XY.1, 0.0) });
        assert!(!check(t, &s, &s.evaluate(), &giv)[0].ok);
        let g = s.evaluate();
        let Expect::Point(k) = (t.answer)(&s, &g)[0].1.clone() else { panic!() };
        s.add("K₁".into(), Def::Point { p: k });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 5: сечение
        let t = &TASKS[4];
        let mut s = (t.build)();
        let giv = given(&s);
        let (c, p) = (id(&s, "Λ"), id(&s, "α"));
        s.add("m".into(), Def::SurfSection { surf: c, plane: p });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 6: обе точки на сфере
        let t = &TASKS[5];
        let mut s = (t.build)();
        let giv = given(&s);
        let (d, sp) = (id(&s, "d"), id(&s, "Σ"));
        s.add("M".into(), Def::PointLS { line: d, surf: sp, index: 0 });
        let v = check(t, &s, &s.evaluate(), &giv);
        assert_eq!(v.iter().filter(|x| x.ok).count(), 1, "одна точка из двух");
        s.add("N".into(), Def::PointLS { line: d, surf: sp, index: 1 });
        let v = check(t, &s, &s.evaluate(), &giv);
        assert!(v.iter().all(|x| x.ok), "{v:?}");

        // 7: развёртка
        let t = &TASKS[6];
        let mut s = (t.build)();
        let giv = given(&s);
        let p = id(&s, "Φ");
        let u = s.add("Φ₀".into(), Def::Unfold { solid: p, at: [0.0, 0.0] });
        let _ = s.place_unfold(u);
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);
    }

    #[test]
    fn json_task_from_solution() {
        // учитель строит решение и сохраняет его как задание
        let mut s = line_plane();
        let (d, a) = (id(&s, "d"), id(&s, "α"));
        let sg = s.add("Σ".into(), Def::PlaneProj { kind: ProjKind::Horizontal, line: d });
        let m = s.add("m".into(), Def::LinePP { a, b: sg });
        let k = s.add("K".into(), Def::PointLL { a: d, b: m });
        let giv: Vec<Id> = ["A", "B", "C", "α", "D", "E", "d"].iter().map(|n| id(&s, n)).collect();
        let tf = task_from_scene(&s, "Пересечение", "Найдите K", "", &giv, &[k]);
        let text = serde_json::to_string(&tf).unwrap();
        let tasks = parse_tasks(&text).unwrap();
        assert_eq!(tasks.len(), 1);
        let t = &tasks[0];
        // ученик получает только исходные данные
        let mut st = t.student_scene();
        assert_eq!(st.objects.len(), 7);
        let given = t.given_ids();
        let g = st.evaluate();
        assert!(!check_answers(t.answers(&st), &st, &g, &given)[0].ok);
        // ученик сдвинул точку D — ответ пересчитан; решает другим инструментом
        if let Some(o) = st.objects.iter_mut().find(|o| o.name == "D") {
            o.def = Def::Point { p: V3::new(95.0, 50.0, 60.0) };
        }
        let (d2, a2) = (id(&st, "d"), id(&st, "α"));
        st.add("X".into(), Def::PointLP { line: d2, plane: a2 });
        let g = st.evaluate();
        let v = check_answers(t.answers(&st), &st, &g, &given);
        assert!(v[0].ok, "{v:?}");
    }

    #[test]
    fn json_formats() {
        let scene = serde_json::to_value(true_length()).unwrap();
        let one = serde_json::json!({
            "title": "НВ", "scene": scene, "given": ["AB"],
            "answers": [{"label": "|AB|", "length": 1.0}]
        });
        assert_eq!(parse_tasks(&one.to_string()).unwrap().len(), 1);
        let many = serde_json::json!({"tasks": [one.clone(), one.clone()]});
        assert_eq!(parse_tasks(&many.to_string()).unwrap().len(), 2);
        assert_eq!(parse_tasks(&serde_json::json!([one]).to_string()).unwrap().len(), 1);
        // ошибки: нет объекта, два вида ответа
        let bad = serde_json::json!({"title": "x", "scene": scene, "given": ["Q"], "answers": [{"length": 1.0}]});
        assert!(parse_tasks(&bad.to_string()).unwrap_err().contains("«Q»"));
        let bad = serde_json::json!({"title": "x", "scene": scene, "answers": [{"length": 1.0, "area": 2.0}]});
        assert!(parse_tasks(&bad.to_string()).is_err());
        // исходные данные включают зависимости
        let t = &parse_tasks(&one.to_string()).unwrap()[0];
        assert_eq!(t.student_scene().objects.len(), 3);
    }
}
