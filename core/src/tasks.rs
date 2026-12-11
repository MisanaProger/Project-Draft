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
    /// Объект, удовлетворяющий условию (для промежуточных шагов: «прямая плоскости α ∥ π₁»).
    Test(Pred),
    /// Объект такого вида не проверяется.
    Unsupported,
}

/// Условие на построенный объект.
#[derive(Clone)]
pub struct Pred(pub std::sync::Arc<dyn Fn(&Geo) -> bool + Send + Sync>);

impl std::fmt::Debug for Pred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pred")
    }
}

fn test(f: impl Fn(&Geo) -> bool + Send + Sync + 'static) -> Expect {
    Expect::Test(Pred(std::sync::Arc::new(f)))
}

/// Ответ задания по текущей геометрии: подписи и ожидаемые объекты.
pub type AnswerFn = fn(&Scene, &HashMap<Id, Geo>) -> Vec<(String, Expect)>;

/// Шаги решения: подсказка шага и, если шаг можно распознать по построенному, — чем
/// он проверяется (`None` — шаг не проверяется, засчитывается, если сделаны следующие).
pub type StepsFn = fn(&Scene, &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)>;

pub struct Task {
    /// Постоянное имя для ссылок (`#task=line-plane`) и утилиты проверки.
    pub id: &'static str,
    /// Номер темы в [`TOPICS`].
    pub topic: usize,
    pub title: &'static str,
    pub text: &'static str,
    pub hint: &'static str,
    pub build: fn() -> Scene,
    /// Ответ по текущей геометрии: подпись и ожидаемый объект.
    pub answer: AnswerFn,
    /// Шаги решения для пошаговой проверки.
    pub steps: StepsFn,
    /// Поправка исходных данных после сдвига точек в варианте (точка — снова на плоскости…).
    pub fixup: fn(&mut Scene),
}

fn no_fix(_: &mut Scene) {}

/// Встроенное задание по постоянному имени (`line-plane`).
pub fn task_by_id(id: &str) -> Option<&'static Task> {
    TASKS.iter().find(|t| t.id == id)
}

fn task_by_title(title: &str) -> &'static Task {
    TASKS.iter().find(|t| t.title == title).expect("встроенное задание")
}

// --- условия для шагов

/// Прямая (отрезок) лежит в плоскости.
fn line_in(g: &Geo, pl: Plane3) -> Option<Line3> {
    let l = g.as_line()?;
    let n = pl.n.normalized();
    (l.d.len() > 1e-9 && n.dot(l.d.normalized()).abs() < 1e-3 && dist_pl(l.p, pl) < 0.5).then_some(l)
}

/// Плоскость проходит через точки `a`, `b` и проецирующая (⊥ π₁ или ⊥ π₂).
fn projecting_through(g: &Geo, a: V3, b: V3) -> bool {
    let Some(pl) = g.as_plane() else { return false };
    let n = pl.n.normalized();
    dist_pl(a, pl) < 0.5 && dist_pl(b, pl) < 0.5 && (n.z.abs() < 1e-3 || n.y.abs() < 1e-3)
}

/// Точка лежит на плоскости.
fn point_on(g: &Geo, pl: Plane3) -> bool {
    g.as_point().is_some_and(|p| dist_pl(p, pl) < 0.5)
}

/// Прямая через точку `p` в направлении `d` (или её отрезок).
fn line_through(g: &Geo, p: V3, d: V3) -> bool {
    let Some(l) = g.as_line() else { return false };
    if l.d.len() < 1e-9 {
        return false;
    }
    let u = l.d.normalized();
    let w = p - l.p;
    u.cross(d.normalized()).len() < 1e-3 && (w - u * w.dot(u)).len() < 0.5
}

/// Основание перпендикуляра из точки на плоскость.
fn foot(p: V3, pl: Plane3) -> V3 {
    p - pl.n * (pl.signed_dist(p) / pl.n.dot(pl.n).max(1e-24))
}

/// Расстояние от точки до плоскости.
fn dist_pl(p: V3, pl: Plane3) -> f64 {
    pl.signed_dist(p).abs() / pl.n.len().max(1e-12)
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

// --- шаги решения встроенных заданий

fn steps_line_plane(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (d, e) = (pt(s, g, "D"), pt(s, g, "E"));
    let pl = plane3(s, g, "A", "B", "C");
    let mut v = vec![(
        "Заключите прямую d во вспомогательную проецирующую плоскость Σ (фронтально- или горизонтально-проецирующую).",
        Some(test(move |x| projecting_through(x, d, e))),
    )];
    v.push((
        "Постройте линию пересечения Σ ∩ α: найдите, где стороны треугольника пересекают след Σ, и перенесите точки по линиям связи.",
        pl.map(|pl| test(move |x| line_in(x, pl).is_some_and(|l| l.d.cross(e - d).dot(l.p - d).abs() < 1.0 * l.d.len() * (e - d).len()))),
    ));
    v.push(("Точка K — пересечение построенной линии с d.", None));
    v.extend(steps_from_answers(s, g, line_plane_answer));
    v.push(("Определите видимость d с помощью конкурирующих точек.", None));
    v
}

fn line_plane_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    (task_by_title("Пересечение прямой с плоскостью").answer)(s, g)
}

/// Пункты ответа как последние шаги.
fn steps_from_answers(s: &Scene, g: &HashMap<Id, Geo>, f: AnswerFn) -> Vec<(&'static str, Option<Expect>)> {
    f(s, g).into_iter().map(|(_, e)| ("Постройте ответ (пункт задания).", Some(e))).collect()
}

fn steps_true_length(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    vec![
        ("Найдите разность высот Δz концов отрезка по фронтальной проекции (или задайте дополнительную плоскость π₄ ∥ A′B′).", None),
        (
            "Постройте прямоугольный треугольник: катеты — A′B′ и Δz; гипотенуза — натуральная величина.",
            Some(Expect::Length((pt(s, g, "B") - pt(s, g, "A")).len())),
        ),
    ]
}

fn steps_two_planes(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (Some(a), Some(b)) = (plane3(s, g, "A", "B", "C"), plane3(s, g, "D", "E", "F")) else { return vec![] };
    let common = move |x: &Geo| point_on(x, a) && point_on(x, b);
    let mut v = vec![
        (
            "Найдите первую общую точку: пересечение стороны одного треугольника с другой плоскостью (через проецирующую плоскость).",
            Some(test(common)),
        ),
        ("Так же найдите вторую общую точку (другая сторона).", Some(test(common))),
    ];
    v.extend(steps_from_answers(s, g, task_by_title("Линия пересечения двух плоскостей").answer));
    v
}

fn steps_point_in_plane(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let pl = plane3(s, g, "A", "B", "C");
    let mut v = vec![(
        "Через K′ проведите вспомогательную прямую плоскости (горизонталь или прямую через вершину) и постройте её фронтальную проекцию.",
        pl.map(|pl| {
            test(move |x| {
                line_in(x, pl).is_some_and(|l| {
                    // горизонтальная проекция прямой проходит через K′
                    let (dx, dy) = (l.d.x, l.d.y);
                    let h = dx.hypot(dy);
                    h > 1e-9 && ((K_XY.0 - l.p.x) * dy - (K_XY.1 - l.p.y) * dx).abs() / h < 0.5
                })
            })
        }),
    )];
    v.extend(steps_from_answers(s, g, task_by_title("Точка в плоскости").answer));
    v
}

fn steps_cone_section(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![
        ("Отметьте на следе α″ характерные точки: на очерковых образующих, на основании, высшую и низшую.", None),
        ("Горизонтальные проекции точек найдите параллелями конуса (плоскостями уровня).", None),
    ];
    v.extend(steps_from_answers(s, g, task_by_title("Сечение конуса плоскостью").answer));
    v
}

fn steps_sphere_line(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (d, e) = (pt(s, g, "D"), pt(s, g, "E"));
    let mut v = vec![
        ("Заключите d в проецирующую плоскость.", Some(test(move |x| projecting_through(x, d, e)))),
        ("Получите натуральный вид окружности сечения и прямой заменой плоскостей проекций (π₄ ∥ следу).", None),
    ];
    v.extend(steps_from_answers(s, g, task_by_title("Пересечение прямой со сферой").answer));
    v
}

fn steps_pyramid_unfold(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let sp = pt(s, g, "S");
    let mut v: Vec<(&'static str, Option<Expect>)> = ["A", "B", "C"]
        .iter()
        .map(|n| {
            (
                "Определите натуральную величину бокового ребра (прямоугольным треугольником или вращением).",
                Some(Expect::Length((pt(s, g, n) - sp).len())),
            )
        })
        .collect();
    v.push(("Постройте грани по трём сторонам, затем основание.", None));
    v.extend(steps_from_answers(s, g, task_by_title("Развёртка пирамиды").answer));
    v
}

fn steps_point_plane_dist(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
    let d = pt(s, g, "D");
    vec![
        ("Постройте горизонталь h плоскости α.", Some(test(move |x| line_in(x, pl).is_some_and(|l| l.d.z.abs() < 1e-3 * l.d.len())))),
        ("Постройте фронталь f плоскости α.", Some(test(move |x| line_in(x, pl).is_some_and(|l| l.d.y.abs() < 1e-3 * l.d.len())))),
        ("Проведите из D перпендикуляр: D′K′ ⊥ h′, D″K″ ⊥ f″.", Some(test(move |x| line_through(x, d, pl.n)))),
        ("Найдите основание K — точку пересечения перпендикуляра с α.", Some(Expect::Point(foot(d, pl)))),
        ("Определите натуральную величину DK — это расстояние.", Some(Expect::Length(dist_pl(d, pl)))),
    ]
}

fn steps_point_line_dist(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
    let dir = b - a;
    vec![
        (
            "Через C проведите плоскость ⊥ AB (горизонталь h′ ⊥ A′B′, фронталь f″ ⊥ A″B″).",
            Some(test(move |x| {
                x.as_plane().is_some_and(|pl| pl.n.normalized().cross(dir.normalized()).len() < 1e-3 && dist_pl(c, pl) < 0.5)
            })),
        ),
        ("Найдите точку M пересечения AB с этой плоскостью.", Some(Expect::Point(a + dir * ((c - a).dot(dir) / dir.dot(dir))))),
        ("Натуральная величина CM — искомое расстояние.", Some(Expect::Length(point_line_dist(c, a, b)))),
    ]
}

fn point_line_dist(c: V3, a: V3, b: V3) -> f64 {
    let d = b - a;
    (c - a).cross(d).len() / d.len().max(1e-12)
}

fn steps_main_lines(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![("Горизонталь: её фронтальная проекция h″ ∥ оси x; найдите, где h″ пересекает стороны, и перенесите на π₁.", None)];
    v.extend(steps_from_answers(s, g, main_lines_answer));
    v
}

fn main_lines_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
    let a = pt(s, g, "A");
    let h = pl.n.cross(V3::Z);
    let f = pl.n.cross(V3::Y);
    if h.len() < 1e-9 || f.len() < 1e-9 {
        return vec![];
    }
    vec![
        ("горизонталь h через A".into(), Expect::Line(a, a + h.normalized() * 40.0)),
        ("фронталь f через A".into(), Expect::Line(a, a + f.normalized() * 40.0)),
    ]
}

fn steps_pyramid_section(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let Some(Geo::Plane(pl, _)) = by_name(s, g, "α") else { return vec![] };
    let sp = pt(s, g, "S");
    let base = [pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C")];
    // точка на α и на одном из боковых рёбер
    let edge_pt = move |x: &Geo| point_on(x, pl) && x.as_point().is_some_and(|p| base.iter().any(|q| dist_poly(p, &[sp, *q]) < 0.5));
    let mut v = vec![
        ("Отметьте на следе α″ точки, где его пересекают фронтальные проекции рёбер.", Some(test(edge_pt))),
        ("Перенесите эти точки по линиям связи на горизонтальные проекции рёбер.", None),
    ];
    v.extend(steps_from_answers(s, g, pyramid_section_answer));
    v
}

fn pyramid_section_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (Some(surf), Some(Geo::Plane(pl, _))) = (by_name(s, g, "Φ"), by_name(s, g, "α")) else { return vec![] };
    let Some(tris) = crate::sections::solid_tris(&surf) else { return vec![] };
    let pts: Vec<V3> = crate::sections::slice(&tris, pl).into_iter().flat_map(|p| p.0).collect();
    if pts.is_empty() { vec![] } else { vec![("сечение Φ ∩ α".into(), Expect::Curve(pts))] }
}

// --- исходные данные новых заданий

fn point_plane_dist() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(105.0, 10.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(65.0, 55.0, 50.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(25.0, 15.0, 20.0) });
    s.add("α".into(), Def::Plane3P { a, b, c });
    s.add("D".into(), Def::Point { p: V3::new(60.0, 10.0, 60.0) });
    s
}

fn point_line_dist_scene() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 15.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 50.0, 45.0) });
    s.add("AB".into(), Def::Segment { a, b });
    s.add("C".into(), Def::Point { p: V3::new(85.0, 55.0, 50.0) });
    s
}

fn main_lines() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(70.0, 30.0, 30.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(110.0, 10.0, 10.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(25.0, 55.0, 55.0) });
    let d = s.add("D".into(), Def::Point { p: V3::new(40.0, 10.0, 5.0) });
    s.add("α".into(), Def::Plane3P { a: b, b: c, c: d });
    let _ = a;
    put_a_on_plane(&mut s);
    s
}

/// Точка A — в плоскости α: высота по её горизонтальной проекции.
fn put_a_on_plane(s: &mut Scene) {
    let g = s.evaluate();
    let (Some(pl), Some(a)) = (by_name(s, &g, "α").and_then(|x| x.as_plane()), s.objects.iter().find(|o| o.name == "A").map(|o| o.id))
    else {
        return;
    };
    let p = pt(s, &g, "A");
    if let Some(k) = intersect_line_plane(Line3 { p: V3::new(p.x, p.y, 0.0), d: V3::Z }, pl)
        && let Some(o) = s.get_mut(a)
    {
        o.def = Def::Point { p: k };
    }
}

fn pyramid_section() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(105.0, 15.0, 0.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(35.0, 20.0, 0.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(75.0, 60.0, 0.0) });
    let sp = s.add("S".into(), Def::Point { p: V3::new(70.0, 30.0, 70.0) });
    s.add("Φ".into(), Def::Pyramid { base: vec![a, b, c], apex: sp });
    let p1 = s.add("1".into(), Def::Point { p: V3::new(125.0, 30.0, 10.0) });
    let p2 = s.add("2".into(), Def::Point { p: V3::new(20.0, 30.0, 55.0) });
    let ab = s.add("a".into(), Def::Segment { a: p1, b: p2 });
    hide(&mut s, ab);
    s.add("α".into(), Def::PlaneProj { kind: ProjKind::Frontal, line: ab });
    s
}

// --- банк задач: темы, общие помощники и задания, добавленные к первым одиннадцати

/// Темы банка задач в порядке курса. У каждого задания — одна из них.
pub const TOPICS: [&str; 6] = [
    "Точка и прямая",
    "Плоскость",
    "Взаимное положение",
    "Метрические задачи",
    "Поверхности и многогранники",
    "Пересечение поверхностей и развёртки",
];

/// Вычислить объект `def`, добавленный к копии сцены, — ответ задания тем же
/// построением, каким его строит инструмент. `None`, если построение невозможно.
fn eval_with(s: &Scene, def: Def) -> Option<Geo> {
    let mut c = s.clone();
    let id = c.add("?".into(), def);
    match c.evaluate().remove(&id) {
        Some(Geo::Invalid(_)) | None => None,
        g => g,
    }
}

fn id_by_name(s: &Scene, name: &str) -> Option<Id> {
    s.objects.iter().find(|o| o.name == name).map(|o| o.id)
}

fn set_point(s: &mut Scene, name: &str, p: V3) {
    if let Some(o) = s.objects.iter_mut().find(|o| o.name == name) {
        o.def = Def::Point { p };
    }
}

/// Сечение поверхности `surf` плоскостью `plane` (по именам) — ожидаемая кривая.
fn section_answer(s: &Scene, g: &HashMap<Id, Geo>, surf: &str, plane: &str) -> Vec<(String, Expect)> {
    let (Some(sf), Some(Geo::Plane(pl, _))) = (by_name(s, g, surf), by_name(s, g, plane)) else { return vec![] };
    let Some(tris) = crate::sections::solid_tris(&sf) else { return vec![] };
    let pts: Vec<V3> = crate::sections::slice(&tris, pl).into_iter().flat_map(|p| p.0).collect();
    if pts.is_empty() { vec![] } else { vec![(format!("сечение {surf} ∩ {plane}"), Expect::Curve(pts))] }
}

/// Вершина S конуса — над центром основания N (после сдвига точек в варианте).
fn upright_cone(s: &mut Scene) {
    let g = s.evaluate();
    let (n, sp) = (pt(s, &g, "N"), pt(s, &g, "S"));
    set_point(s, "S", V3::new(n.x, n.y, sp.z));
}

// Точка и прямая

fn line_traces() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 15.0, 45.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(45.0, 50.0, 15.0) });
    s.add("AB".into(), Def::Segment { a, b });
    s
}

fn line_traces_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (a, b) = (pt(s, g, "A"), pt(s, g, "B"));
    let l = Line3 { p: a, d: b - a };
    let (Some(m), Some(n)) = (intersect_line_plane(l, Plane3 { n: V3::Z, d: 0.0 }), intersect_line_plane(l, Plane3 { n: V3::Y, d: 0.0 }))
    else {
        return vec![];
    };
    vec![("горизонтальный след M (z = 0)".into(), Expect::Point(m)), ("фронтальный след N (y = 0)".into(), Expect::Point(n))]
}

fn steps_line_traces(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![(
        "Продолжите A″B″ до оси x: там фронтальная проекция горизонтального следа M″; M′ — на продолжении A′B′ по линии связи.",
        None,
    )];
    v.extend(steps_from_answers(s, g, line_traces_answer));
    v
}

/// Отношение AC : CB в задании «деление отрезка».
const DIV: (f64, f64) = (2.0, 3.0);

fn divide_segment() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(110.0, 10.0, 15.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(30.0, 55.0, 60.0) });
    s.add("AB".into(), Def::Segment { a, b });
    s
}

fn divide_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (a, b) = (pt(s, g, "A"), pt(s, g, "B"));
    vec![("точка C, AC : CB = 2 : 3".into(), Expect::Point(a + (b - a) * (DIV.0 / (DIV.0 + DIV.1))))]
}

fn steps_divide(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![
        ("Из A′ проведите вспомогательный луч и отложите на нём 5 равных частей.", None),
        ("Конец пятой части соедините с B′; через конец второй части проведите параллельную прямую — она отметит C′.", None),
    ];
    v.extend(steps_from_answers(s, g, divide_answer));
    v.push(("C″ — на A″B″ по линии связи (отношение сохраняется во всех проекциях).", None));
    v
}

// Плоскость

fn plane_traces() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 15.0, 20.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(60.0, 45.0, 50.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(30.0, 20.0, 15.0) });
    s.add("α".into(), Def::Plane3P { a, b, c });
    s
}

fn plane_traces_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
    let tr = |n: V3| intersect_planes(pl, Plane3 { n, d: 0.0 });
    let (Some(h), Some(f)) = (tr(V3::Z), tr(V3::Y)) else { return vec![] };
    vec![
        ("горизонтальный след h₀ (α ∩ π₁)".into(), Expect::Line(h.p, h.p + h.d * 50.0)),
        ("фронтальный след f₀ (α ∩ π₂)".into(), Expect::Line(f.p, f.p + f.d * 50.0)),
    ]
}

fn steps_plane_traces(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
    let on_h = move |x: &Geo| point_on(x, pl) && x.as_point().is_some_and(|p| p.z.abs() < 0.5);
    let mut v = vec![
        ("Постройте горизонтальный след одной из сторон треугольника (точку прямой с z = 0).", Some(test(on_h))),
        ("Так же — горизонтальный след другой стороны; через два следа пройдёт h₀.", Some(test(on_h))),
    ];
    v.extend(steps_from_answers(s, g, plane_traces_answer));
    v.push(("Проверка: h₀ и f₀ пересекаются на оси x в точке схода следов X.", None));
    v
}

fn parallel_plane() -> Scene {
    let mut s = plane_traces();
    s.add("D".into(), Def::Point { p: V3::new(70.0, 60.0, 15.0) });
    s
}

fn parallel_plane_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
    let d = pt(s, g, "D");
    vec![("плоскость β ∋ D, β ∥ α".into(), Expect::Plane(Plane3 { n: pl.n, d: pl.n.dot(d) }))]
}

fn steps_parallel_plane(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, b, c, d) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"), pt(s, g, "D"));
    let mut v: Vec<(&'static str, Option<Expect>)> = vec![
        ("Через D проведите прямую m ∥ AB: m′ ∥ A′B′, m″ ∥ A″B″.", Some(test(move |x| line_through(x, d, b - a)))),
        ("Через D проведите прямую n ∥ AC.", Some(test(move |x| line_through(x, d, c - a)))),
    ];
    v.push(("Две пересекающиеся прямые m и n задают плоскость β ∥ α.", None));
    v.extend(steps_from_answers(s, g, parallel_plane_answer));
    v
}

fn plane_par_line() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(105.0, 15.0, 20.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(55.0, 45.0, 55.0) });
    s.add("a".into(), Def::Segment { a, b });
    let c = s.add("C".into(), Def::Point { p: V3::new(90.0, 55.0, 15.0) });
    let d = s.add("D".into(), Def::Point { p: V3::new(30.0, 20.0, 40.0) });
    s.add("b".into(), Def::Segment { a: c, b: d });
    s
}

fn plane_par_line_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (a, b, c, d) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"), pt(s, g, "D"));
    let n = (b - a).cross(d - c);
    if n.len() < 1e-6 * (b - a).len() * (d - c).len() {
        return vec![];
    }
    vec![("плоскость α ⊃ a, α ∥ b".into(), Expect::Plane(Plane3 { n, d: n.dot(a) }))]
}

fn steps_plane_par_line(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, c, d) = (pt(s, g, "A"), pt(s, g, "C"), pt(s, g, "D"));
    let mut v: Vec<(&'static str, Option<Expect>)> =
        vec![("Через точку A прямой a проведите прямую m ∥ b: m′ ∥ C′D′, m″ ∥ C″D″.", Some(test(move |x| line_through(x, a, d - c))))];
    v.push(("Пересекающиеся прямые a и m задают искомую плоскость α ∥ b (признак параллельности прямой и плоскости).", None));
    v.extend(steps_from_answers(s, g, plane_par_line_answer));
    v
}

// Метрические задачи

fn perp_plane() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(105.0, 10.0, 15.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(40.0, 45.0, 55.0) });
    s.add("AB".into(), Def::Segment { a, b });
    s.add("C".into(), Def::Point { p: V3::new(60.0, 15.0, 25.0) });
    s
}

fn perp_plane_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
    let n = b - a;
    if n.len() < 1e-9 {
        return vec![];
    }
    vec![("плоскость γ ∋ C, γ ⊥ AB".into(), Expect::Plane(Plane3 { n, d: n.dot(c) }))]
}

fn steps_perp_plane(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
    let n = b - a;
    let mut v: Vec<(&'static str, Option<Expect>)> = vec![
        (
            "Через C проведите горизонталь h: h″ ∥ оси x, h′ ⊥ A′B′ (прямой угол проецируется без искажения).",
            Some(test(move |x| line_through(x, c, n.cross(V3::Z)))),
        ),
        ("Через C проведите фронталь f: f′ ∥ оси x, f″ ⊥ A″B″.", Some(test(move |x| line_through(x, c, n.cross(V3::Y))))),
        ("Горизонталь и фронталь задают искомую плоскость γ(h, f).", None),
    ];
    v.extend(steps_from_answers(s, g, perp_plane_answer));
    v
}

fn parallel_lines() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(110.0, 15.0, 10.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(50.0, 40.0, 45.0) });
    s.add("a".into(), Def::Segment { a, b });
    let c = s.add("C".into(), Def::Point { p: V3::new(90.0, 50.0, 45.0) });
    let d = s.add("D".into(), Def::Point { p: V3::new(40.0, 50.0, 45.0) });
    s.add("b".into(), Def::Segment { a: c, b: d });
    fix_parallel(&mut s);
    s
}

/// Прямая b(CD) ∥ a(AB): D = C + 0,8·AB.
fn fix_parallel(s: &mut Scene) {
    let g = s.evaluate();
    let (a, b, c) = (pt(s, &g, "A"), pt(s, &g, "B"), pt(s, &g, "C"));
    set_point(s, "D", c + (b - a) * 0.8);
}

fn parallel_lines_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
    if (b - a).len() < 1e-9 {
        return vec![];
    }
    vec![("расстояние между a и b (натуральная величина)".into(), Expect::Length(point_line_dist(c, a, b)))]
}

fn steps_parallel_lines(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
    let dir = b - a;
    let mut v: Vec<(&'static str, Option<Expect>)> = vec![
        (
            "Через точку C прямой b проведите плоскость ⊥ a (горизонталь h′ ⊥ A′B′, фронталь f″ ⊥ A″B″).",
            Some(test(move |x| {
                x.as_plane().is_some_and(|pl| pl.n.normalized().cross(dir.normalized()).len() < 1e-3 && dist_pl(c, pl) < 0.5)
            })),
        ),
        ("Найдите точку M пересечения прямой a с этой плоскостью.", Some(Expect::Point(a + dir * ((c - a).dot(dir) / dir.dot(dir))))),
    ];
    v.extend(steps_from_answers(s, g, parallel_lines_answer));
    v
}

// Поверхности и многогранники

/// Горизонтальная проекция точки K задания «точка на поверхности конуса».
const KC_XY: (f64, f64) = (82.0, 28.0);

fn upright_cone_scene(r: f64, h: f64) -> (Scene, Id) {
    let mut s = Scene::default();
    let n = s.add("N".into(), Def::Point { p: V3::new(70.0, 40.0, 0.0) });
    let k = s.add("k".into(), Def::Circle { c: n, axis: Axis::Z, r });
    let sp = s.add("S".into(), Def::Point { p: V3::new(70.0, 40.0, h) });
    let cone = s.add("Λ".into(), Def::SurfCone { dir: k, apex: sp });
    (s, cone)
}

fn cone_point() -> Scene {
    upright_cone_scene(32.0, 70.0).0
}

fn cone_point_answer(s: &Scene, _: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let Some(surf) = id_by_name(s, "Λ") else { return vec![] };
    match eval_with(s, Def::PointSurf { surf, proj: Proj::H, uv: KC_XY, back: false }) {
        Some(Geo::Point(p)) => vec![("точка K на боковой поверхности".into(), Expect::Point(p))],
        _ => vec![],
    }
}

fn steps_cone_point(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![
        (
            "Через K′ проведите вспомогательную линию поверхности: образующую S′1′ до окружности основания или параллель — окружность с центром S′.",
            None,
        ),
        ("Постройте фронтальную проекцию этой линии (1″ — на основании, параллель — горизонтальный отрезок).", None),
    ];
    v.extend(steps_from_answers(s, g, cone_point_answer));
    v
}

fn sphere_section() -> Scene {
    let mut s = Scene::default();
    let o = s.add("O₁".into(), Def::Point { p: V3::new(70.0, 40.0, 40.0) });
    s.add("Σ".into(), Def::Sphere { c: o, r: 32.0 });
    let p1 = s.add("1".into(), Def::Point { p: V3::new(115.0, 40.0, 70.0) });
    let p2 = s.add("2".into(), Def::Point { p: V3::new(25.0, 40.0, 20.0) });
    let ab = s.add("a".into(), Def::Segment { a: p1, b: p2 });
    hide(&mut s, ab);
    s.add("α".into(), Def::PlaneProj { kind: ProjKind::Frontal, line: ab });
    s
}

fn sphere_section_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    section_answer(s, g, "Σ", "α")
}

fn steps_sphere_section(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![
        ("Фронтальная проекция сечения — отрезок на следе α″ внутри очерка сферы.", None),
        ("Горизонтальная проекция — эллипс: его малая ось — проекция этого отрезка, большая — диаметр окружности сечения.", None),
        ("Точки на экваторе и главном меридиане (видимость!) найдите по линиям связи, промежуточные — параллелями сферы.", None),
    ];
    v.extend(steps_from_answers(s, g, sphere_section_answer));
    v
}

fn cone_line() -> Scene {
    let (mut s, _) = upright_cone_scene(32.0, 75.0);
    let d = s.add("D".into(), Def::Point { p: V3::new(120.0, 25.0, 15.0) });
    let e = s.add("E".into(), Def::Point { p: V3::new(25.0, 50.0, 35.0) });
    s.add("d".into(), Def::Segment { a: d, b: e });
    s
}

fn cone_line_answer(s: &Scene, _: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (Some(line), Some(surf)) = (id_by_name(s, "d"), id_by_name(s, "Λ")) else { return vec![] };
    let pts: Vec<V3> = (0..2).filter_map(|index| eval_with(s, Def::PointLS { line, surf, index })).filter_map(|g| g.as_point()).collect();
    if pts.len() < 2 || (pts[0] - pts[1]).len() < 2.0 {
        return vec![];
    }
    vec![("первая точка d ∩ Λ".into(), Expect::Point(pts[0])), ("вторая точка d ∩ Λ".into(), Expect::Point(pts[1]))]
}

fn steps_cone_line(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (sp, d, e) = (pt(s, g, "S"), pt(s, g, "D"), pt(s, g, "E"));
    let through = move |x: &Geo| x.as_plane().is_some_and(|pl| [sp, d, e].iter().all(|p| dist_pl(*p, pl) < 0.5));
    let mut v = vec![
        ("Заключите d в плоскость, проходящую через вершину S: она рассечёт конус по двум образующим.", Some(test(through))),
        ("Найдите след этой плоскости на плоскости основания и точки, где он пересекает окружность основания.", None),
        ("Через эти точки и S проведите образующие — точки их пересечения с d искомые.", None),
    ];
    v.extend(steps_from_answers(s, g, cone_line_answer));
    v
}

// Пересечение поверхностей и развёртки

fn sphere_cylinder() -> Scene {
    let mut s = Scene::default();
    let o = s.add("O₁".into(), Def::Point { p: V3::new(75.0, 45.0, 40.0) });
    s.add("Σ".into(), Def::Sphere { c: o, r: 35.0 });
    let n = s.add("N".into(), Def::Point { p: V3::new(95.0, 35.0, 0.0) });
    let k = s.add("k".into(), Def::Circle { c: n, axis: Axis::Z, r: 20.0 });
    let g0 = s.add("G₀".into(), Def::Point { p: V3::new(95.0, 35.0, 0.0) });
    let g1 = s.add("G₁".into(), Def::Point { p: V3::new(95.0, 35.0, 85.0) });
    let genr = s.add("g".into(), Def::Segment { a: g0, b: g1 });
    for id in [g0, g1, genr] {
        hide(&mut s, id);
    }
    let cyl = s.add("Φ".into(), Def::SurfCyl { dir: k, genr, bound: None });
    if let Some(o) = s.get_mut(cyl) {
        o.color = [203, 75, 22];
    }
    s
}

/// Образующая цилиндра — вертикальна и проходит через центр N.
fn fix_cylinder(s: &mut Scene) {
    let g = s.evaluate();
    let n = pt(s, &g, "N");
    set_point(s, "N", V3::new(n.x, n.y, 0.0));
    set_point(s, "G₀", V3::new(n.x, n.y, 0.0));
    set_point(s, "G₁", V3::new(n.x, n.y, 85.0));
}

fn sphere_cylinder_answer(s: &Scene, _: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let (Some(a), Some(b)) = (id_by_name(s, "Σ"), id_by_name(s, "Φ")) else { return vec![] };
    let def = Def::SurfInter { a, b, method: crate::scene::InterMethod::None, meds: crate::scene::default_meds(), step: 0 };
    let pts: Vec<V3> = match eval_with(s, def) {
        Some(Geo::Curves(parts)) => parts.into_iter().flat_map(|(p, c)| closed_pts(&p, c)).collect(),
        Some(Geo::Curve(p, c)) => closed_pts(&p, c),
        _ => return vec![],
    };
    if pts.len() < 3 { vec![] } else { vec![("линия пересечения Σ ∩ Φ".into(), Expect::Curve(pts))] }
}

fn steps_sphere_cylinder(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let mut v = vec![
        ("Цилиндр горизонтально-проецирующий: горизонтальная проекция линии пересечения — дуга окружности k′ внутри очерка сферы.", None),
        ("Отметьте опорные точки: на главном меридиане и экваторе сферы, на очерковых образующих цилиндра.", None),
        (
            "Через точки дуги проводите фронтальные (или горизонтальные) плоскости уровня: они режут сферу по окружностям — на них фронтальные проекции точек.",
            None,
        ),
    ];
    v.extend(steps_from_answers(s, g, sphere_cylinder_answer));
    v.push(("Соедините точки плавной кривой с учётом видимости.", None));
    v
}

fn prism_unfold() -> Scene {
    let mut s = Scene::default();
    let a = s.add("A".into(), Def::Point { p: V3::new(100.0, 15.0, 0.0) });
    let b = s.add("B".into(), Def::Point { p: V3::new(55.0, 10.0, 0.0) });
    let c = s.add("C".into(), Def::Point { p: V3::new(70.0, 50.0, 0.0) });
    let top = s.add("A₁".into(), Def::Point { p: V3::new(85.0, 30.0, 55.0) });
    s.add("Ψ".into(), Def::Prism { base: vec![a, b, c], top });
    s
}

/// Площадь полной поверхности многогранника.
fn poly_area(s: &Scene, g: &HashMap<Id, Geo>, name: &str) -> Vec<(String, Expect)> {
    match by_name(s, g, name) {
        Some(Geo::Poly(pg)) => {
            let a: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() * 0.5).sum();
            vec![("развёртка полной поверхности".into(), Expect::Area(a))]
        }
        _ => vec![],
    }
}

fn prism_unfold_answer(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    poly_area(s, g, "Ψ")
}

fn steps_prism_unfold(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (a, a1) = (pt(s, g, "A"), pt(s, g, "A₁"));
    let mut v = vec![
        ("Определите натуральную величину бокового ребра.", Some(Expect::Length((a1 - a).len()))),
        (
            "Призма наклонная: постройте нормальное сечение (плоскостью ⊥ рёбрам) и его натуральную величину — способ нормального сечения.",
            None,
        ),
        ("Разверните нормальное сечение в прямую, через его точки проведите рёбра ⊥ ей и отложите их длины; пристройте основания.", None),
    ];
    v.extend(steps_from_answers(s, g, prism_unfold_answer));
    v
}

fn cone_unfold() -> Scene {
    upright_cone_scene(30.0, 60.0).0
}

fn cone_unfold_answer(s: &Scene, _: &HashMap<Id, Geo>) -> Vec<(String, Expect)> {
    let Some(solid) = id_by_name(s, "Λ") else { return vec![] };
    match eval_with(s, Def::Unfold { solid, at: [0.0, 0.0] }) {
        Some(Geo::Sheet(sh)) => vec![("развёртка конуса (боковая поверхность и основание)".into(), Expect::Area(sh.area()))],
        _ => vec![],
    }
}

fn steps_cone_unfold(s: &Scene, g: &HashMap<Id, Geo>) -> Vec<(&'static str, Option<Expect>)> {
    let (n, sp) = (pt(s, g, "N"), pt(s, g, "S"));
    let r = s
        .objects
        .iter()
        .find_map(|o| match o.def {
            Def::Circle { r, .. } if o.name == "k" => Some(r),
            _ => None,
        })
        .unwrap_or(30.0);
    let l = ((sp - n).len().powi(2) + r * r).sqrt();
    let mut v = vec![
        ("Натуральная величина образующей l — очерковая образующая на π₂ (конус прямой).", Some(Expect::Length(l))),
        ("Угол сектора φ = 360°·r / l; впишите в окружность основания 12 хорд и отложите их по дуге радиуса l.", None),
    ];
    v.extend(steps_from_answers(s, g, cone_unfold_answer));
    v
}

/// Встроенный банк задач — по темам курса ([`TOPICS`]), внутри темы — от простого к сложному.
pub const TASKS: [Task; 24] = [
    Task {
        id: "true-length",
        topic: 0,
        title: "Натуральная величина отрезка",
        text: "Определите натуральную величину отрезка AB на эпюре.",
        hint: "Инструмент «Прямоугольный треугольник»: катеты — проекция отрезка и разность \
               координат концов, гипотенуза — натуральная величина. Другой способ — замена \
               плоскостей проекций: дополнительная плоскость ∥ AB.",
        build: true_length,
        steps: steps_true_length,
        fixup: no_fix,
        answer: |s, g| vec![("натуральная величина |AB|".into(), Expect::Length((pt(s, g, "B") - pt(s, g, "A")).len()))],
    },
    Task {
        id: "line-traces",
        topic: 0,
        title: "Следы прямой",
        text: "Постройте горизонтальный M и фронтальный N следы прямой AB.",
        hint: "Горизонтальный след — точка прямой на π₁ (z = 0): продолжите A″B″ до оси x и перенесите точку на A′B′ по линии связи. \
               Фронтальный след (y = 0) — так же, начиная с A′B′. Инструмент «Пересечение прямой и плоскости» с плоскостью уровня даёт следы сразу.",
        build: line_traces,
        steps: steps_line_traces,
        fixup: no_fix,
        answer: line_traces_answer,
    },
    Task {
        id: "divide-segment",
        topic: 0,
        title: "Деление отрезка в отношении",
        text: "Постройте на отрезке AB точку C, которая делит его в отношении AC : CB = 2 : 3.",
        hint: "Отношение отрезков прямой сохраняется в проекциях. Разделите A′B′ по теореме Фалеса: вспомогательный луч из A′, \
               пять равных частей, параллельные прямые. C″ найдите по линии связи.",
        build: divide_segment,
        steps: steps_divide,
        fixup: no_fix,
        answer: divide_answer,
    },
    Task {
        id: "point-in-plane",
        topic: 1,
        title: "Точка в плоскости",
        text: "Точка K(60; 30; z) принадлежит плоскости α(ABC). Постройте её проекции K′ и K″.",
        hint: "Через K′ проведите в горизонтальной проекции прямую плоскости (например, \
               горизонталь или прямую через вершину), постройте её фронтальную проекцию по \
               точкам на сторонах треугольника — K″ лежит на ней на линии связи.",
        build: point_in_plane,
        steps: steps_point_in_plane,
        fixup: no_fix,
        answer: |s, g| {
            let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
            let l = Line3 { p: V3::new(K_XY.0, K_XY.1, 0.0), d: V3::Z };
            intersect_line_plane(l, pl).map(|k| vec![("точка K ∈ α".to_string(), Expect::Point(k))]).unwrap_or_default()
        },
    },
    Task {
        id: "main-lines",
        topic: 1,
        title: "Горизонталь и фронталь плоскости",
        text: "Через точку A плоскости α(BCD) проведите горизонталь h и фронталь f плоскости.",
        hint: "У горизонтали фронтальная проекция ∥ оси x: проведите h″ через A″, найдите точки на сторонах \
               треугольника и постройте h′. У фронтали ∥ оси x горизонтальная проекция f′. \
               Инструмент «Линии плоскости» строит их сразу.",
        build: main_lines,
        steps: steps_main_lines,
        fixup: put_a_on_plane,
        answer: main_lines_answer,
    },
    Task {
        id: "plane-traces",
        topic: 1,
        title: "Следы плоскости",
        text: "Постройте горизонтальный h₀ и фронтальный f₀ следы плоскости α(ABC).",
        hint: "След плоскости проходит через одноимённые следы её прямых: найдите горизонтальные следы двух сторон треугольника — \
               через них пройдёт h₀; так же f₀ — через фронтальные следы. Следы пересекаются на оси x.",
        build: plane_traces,
        steps: steps_plane_traces,
        fixup: no_fix,
        answer: plane_traces_answer,
    },
    Task {
        id: "parallel-plane",
        topic: 1,
        title: "Плоскость, параллельная данной",
        text: "Через точку D проведите плоскость β, параллельную плоскости α(ABC).",
        hint: "Плоскости параллельны, если две пересекающиеся прямые одной соответственно параллельны двум прямым другой. \
               Через D проведите m ∥ AB и n ∥ AC. Инструмент «Плоскость через точку ∥ плоскости» строит β сразу.",
        build: parallel_plane,
        steps: steps_parallel_plane,
        fixup: no_fix,
        answer: parallel_plane_answer,
    },
    Task {
        id: "line-plane",
        topic: 2,
        title: "Пересечение прямой с плоскостью",
        text: "Постройте точку K пересечения прямой d с плоскостью α(ABC) и определите видимость прямой.",
        hint: "Заключите d во вспомогательную проецирующую плоскость (инструмент «Проецирующая плоскость»), \
               постройте линию пересечения её с α и найдите, где эта линия пересекает d. \
               Можно и сразу инструментом «Пересечение прямой и плоскости».",
        build: line_plane,
        steps: steps_line_plane,
        fixup: no_fix,
        answer: |s, g| {
            let (d, e) = (pt(s, g, "D"), pt(s, g, "E"));
            plane3(s, g, "A", "B", "C")
                .and_then(|pl| intersect_line_plane(Line3 { p: d, d: e - d }, pl))
                .map(|k| vec![("точка K = d ∩ α".to_string(), Expect::Point(k))])
                .unwrap_or_default()
        },
    },
    Task {
        id: "two-planes",
        topic: 2,
        title: "Линия пересечения двух плоскостей",
        text: "Постройте линию пересечения плоскостей α(ABC) и β(DEF).",
        hint: "Найдите две точки, общие для обеих плоскостей: например, точки пересечения \
               сторон одного треугольника с другой плоскостью (способ вспомогательных \
               проецирующих плоскостей). Или инструмент «Линия пересечения плоскостей».",
        build: two_planes,
        steps: steps_two_planes,
        fixup: no_fix,
        answer: |s, g| match (plane3(s, g, "A", "B", "C"), plane3(s, g, "D", "E", "F")) {
            (Some(a), Some(b)) => {
                intersect_planes(a, b).map(|l| vec![("прямая α ∩ β".to_string(), Expect::Line(l.p, l.p + l.d * 50.0))]).unwrap_or_default()
            }
            _ => vec![],
        },
    },
    Task {
        id: "plane-parallel-to-line",
        topic: 2,
        title: "Плоскость через прямую, параллельная другой прямой",
        text: "Через прямую a(AB) проведите плоскость α, параллельную прямой b(CD).",
        hint: "Прямая параллельна плоскости, если она параллельна какой-нибудь прямой этой плоскости. Через точку A \
               проведите m ∥ b (инструмент «Параллельная прямая»): плоскость α задают пересекающиеся прямые a и m.",
        build: plane_par_line,
        steps: steps_plane_par_line,
        fixup: no_fix,
        answer: plane_par_line_answer,
    },
    Task {
        id: "point-plane-distance",
        topic: 3,
        title: "Расстояние от точки до плоскости",
        text: "Определите расстояние от точки D до плоскости α(ABC): постройте основание перпендикуляра K и натуральную величину DK.",
        hint: "Перпендикуляр к плоскости: его горизонтальная проекция ⊥ горизонтали h′, фронтальная ⊥ фронтали f″. \
               Основание K — пересечение перпендикуляра с α (вспомогательная проецирующая плоскость). \
               Натуральная величина DK — прямоугольным треугольником. Инструмент «Перпендикуляр» строит K сразу.",
        build: point_plane_dist,
        steps: steps_point_plane_dist,
        fixup: no_fix,
        answer: |s, g| {
            let Some(pl) = plane3(s, g, "A", "B", "C") else { return vec![] };
            let d = pt(s, g, "D");
            vec![
                ("основание перпендикуляра K".into(), Expect::Point(foot(d, pl))),
                ("расстояние |DK| (натуральная величина)".into(), Expect::Length(dist_pl(d, pl))),
            ]
        },
    },
    Task {
        id: "point-line-distance",
        topic: 3,
        title: "Расстояние от точки до прямой",
        text: "Определите расстояние от точки C до прямой AB: постройте основание перпендикуляра M и натуральную величину CM.",
        hint: "Через C проведите плоскость ⊥ AB (h′ ⊥ A′B′, f″ ⊥ A″B″), найдите точку M пересечения AB с ней; \
               |CM| — натуральной величиной. Другой путь — две замены плоскостей: AB становится проецирующей.",
        build: point_line_dist_scene,
        steps: steps_point_line_dist,
        fixup: no_fix,
        answer: |s, g| {
            let (a, b, c) = (pt(s, g, "A"), pt(s, g, "B"), pt(s, g, "C"));
            let d = b - a;
            if d.len() < 1e-9 {
                return vec![];
            }
            vec![
                ("основание перпендикуляра M".into(), Expect::Point(a + d * ((c - a).dot(d) / d.dot(d)))),
                ("расстояние |CM| (натуральная величина)".into(), Expect::Length(point_line_dist(c, a, b))),
            ]
        },
    },
    Task {
        id: "perpendicular-plane",
        topic: 3,
        title: "Плоскость, перпендикулярная прямой",
        text: "Через точку C проведите плоскость γ, перпендикулярную прямой AB.",
        hint: "Задайте γ горизонталью и фронталью через C: h′ ⊥ A′B′, f″ ⊥ A″B″ (теорема о проецировании прямого угла). \
               Инструмент «Плоскость через точку ⊥ прямой» строит γ сразу.",
        build: perp_plane,
        steps: steps_perp_plane,
        fixup: no_fix,
        answer: perp_plane_answer,
    },
    Task {
        id: "parallel-lines-distance",
        topic: 3,
        title: "Расстояние между параллельными прямыми",
        text: "Определите расстояние между параллельными прямыми a(AB) и b(CD).",
        hint: "Через точку C прямой b проведите плоскость ⊥ a, найдите точку M пересечения a с ней; |CM| — расстояние, \
               его натуральную величину найдите прямоугольным треугольником. Другой путь — замена плоскостей: прямые становятся проецирующими.",
        build: parallel_lines,
        steps: steps_parallel_lines,
        fixup: fix_parallel,
        answer: parallel_lines_answer,
    },
    Task {
        id: "cone-point",
        topic: 4,
        title: "Точка на поверхности конуса",
        text: "Точка K(82; 28; z) лежит на боковой поверхности конуса Λ. Постройте K″.",
        hint: "Через K′ проведите вспомогательную линию поверхности — образующую или параллель (окружность с центром S′), \
               постройте её фронтальную проекцию: K″ лежит на ней на линии связи. Инструмент «Точка на поверхности» строит K сразу.",
        build: cone_point,
        steps: steps_cone_point,
        fixup: upright_cone,
        answer: cone_point_answer,
    },
    Task {
        id: "cone-section",
        topic: 4,
        title: "Сечение конуса плоскостью",
        text: "Постройте сечение конуса Λ фронтально-проецирующей плоскостью α.",
        hint: "Фронтальная проекция сечения лежит на следе α. Горизонтальную проекцию \
               постройте по точкам с помощью горизонтальных плоскостей уровня (параллели \
               конуса). Инструмент «Сечение поверхности плоскостью» строит сечение сразу.",
        build: cone_section,
        steps: steps_cone_section,
        fixup: no_fix,
        answer: |s, g| {
            let (Some(surf), Some(Geo::Plane(pl, _))) = (by_name(s, g, "Λ"), by_name(s, g, "α")) else { return vec![] };
            let Some(tris) = crate::sections::solid_tris(&surf) else { return vec![] };
            let parts = crate::sections::slice(&tris, pl);
            let pts: Vec<V3> = parts.into_iter().flat_map(|p| p.0).collect();
            if pts.is_empty() { vec![] } else { vec![("сечение Λ ∩ α".into(), Expect::Curve(pts))] }
        },
    },
    Task {
        id: "sphere-section",
        topic: 4,
        title: "Сечение сферы плоскостью",
        text: "Постройте сечение сферы Σ фронтально-проецирующей плоскостью α.",
        hint: "Сечение — окружность; на π₂ она проецируется в отрезок на следе α″, на π₁ — в эллипс. Точки эллипса найдите \
               параллелями сферы (горизонтальными плоскостями уровня). Инструмент «Сечение поверхности плоскостью» строит сечение сразу.",
        build: sphere_section,
        steps: steps_sphere_section,
        fixup: no_fix,
        answer: sphere_section_answer,
    },
    Task {
        id: "pyramid-section",
        topic: 4,
        title: "Сечение пирамиды плоскостью",
        text: "Постройте сечение пирамиды Φ фронтально-проецирующей плоскостью α.",
        hint: "Фронтальная проекция сечения лежит на следе α″: точки пересечения следа с проекциями рёбер. \
               Горизонтальные проекции точек найдите по линиям связи на проекциях тех же рёбер. \
               Инструмент «Сечение поверхности плоскостью» строит сечение сразу.",
        build: pyramid_section,
        steps: steps_pyramid_section,
        fixup: no_fix,
        answer: pyramid_section_answer,
    },
    Task {
        id: "sphere-line",
        topic: 4,
        title: "Пересечение прямой со сферой",
        text: "Постройте точки M и N пересечения прямой d со сферой Σ.",
        hint: "Заключите d в проецирующую плоскость: она рассечёт сферу по окружности. \
               Натуральную величину этой окружности и прямой получите заменой плоскостей \
               проекций. Инструмент «Пересечение прямой с поверхностью» строит точки сразу.",
        build: sphere_line,
        steps: steps_sphere_line,
        fixup: no_fix,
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
            vec![("первая точка".into(), Expect::Point(d + u * (-b - q))), ("вторая точка".into(), Expect::Point(d + u * (-b + q)))]
        },
    },
    Task {
        id: "cone-line",
        topic: 4,
        title: "Пересечение прямой с конусом",
        text: "Постройте точки пересечения прямой d с поверхностью конуса Λ.",
        hint: "Заключите d в плоскость, проходящую через вершину S (задайте её прямой d и точкой S): она рассечёт конус по образующим. \
               Точки пересечения образующих с d — искомые. Инструмент «Пересечение прямой с поверхностью» строит точки сразу.",
        build: cone_line,
        steps: steps_cone_line,
        fixup: upright_cone,
        answer: cone_line_answer,
    },
    Task {
        id: "sphere-cylinder",
        topic: 5,
        title: "Линия пересечения сферы и цилиндра",
        text: "Постройте линию пересечения сферы Σ с цилиндром Φ, ось которого перпендикулярна π₁.",
        hint: "Цилиндр проецирующий: горизонтальная проекция линии уже есть — дуга k′ внутри очерка сферы. Фронтальные проекции \
               точек найдите плоскостями уровня. Инструмент «Линия пересечения поверхностей» строит линию сразу.",
        build: sphere_cylinder,
        steps: steps_sphere_cylinder,
        fixup: fix_cylinder,
        answer: sphere_cylinder_answer,
    },
    Task {
        id: "pyramid-unfold",
        topic: 5,
        title: "Развёртка пирамиды",
        text: "Постройте полную развёртку пирамиды Φ (боковые грани и основание).",
        hint: "Определите натуральные величины рёбер (прямоугольным треугольником или \
               вращением) и постройте грани по трём сторонам. Инструмент «Развёртка» строит \
               развёртку сразу.",
        build: pyramid_unfold,
        steps: steps_pyramid_unfold,
        fixup: no_fix,
        answer: |s, g| match by_name(s, g, "Φ") {
            Some(Geo::Poly(pg)) => {
                let a: f64 = pg.tris().iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).len() * 0.5).sum();
                vec![("развёртка полной поверхности".into(), Expect::Area(a))]
            }
            _ => vec![],
        },
    },
    Task {
        id: "prism-unfold",
        topic: 5,
        title: "Развёртка призмы",
        text: "Постройте полную развёртку наклонной призмы Ψ.",
        hint: "Способ нормального сечения: плоскость ⊥ боковым рёбрам, натуральная величина сечения, развёртка его периметра \
               в прямую и рёбра перпендикулярно ей. Инструмент «Развёртка» строит развёртку сразу.",
        build: prism_unfold,
        steps: steps_prism_unfold,
        fixup: no_fix,
        answer: prism_unfold_answer,
    },
    Task {
        id: "cone-unfold",
        topic: 5,
        title: "Развёртка конуса",
        text: "Постройте полную развёртку прямого кругового конуса Λ (боковая поверхность и основание).",
        hint: "Боковая поверхность — круговой сектор радиусом, равным образующей l, с углом φ = 360°·r / l. \
               Практически дугу строят по хордам: 12 хорд окружности основания. Инструмент «Развёртка» строит развёртку сразу.",
        build: cone_unfold,
        steps: steps_cone_unfold,
        fixup: no_fix,
        answer: cone_unfold_answer,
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
        (Expect::Length(l), Geo::Flat(segs, _)) => segs.iter().any(|(a, b)| ((b.0 - a.0).hypot(b.1 - a.1) - l).abs() < tol.max(l * 0.01)),
        (Expect::Curve(pts), _) => {
            let parts: Vec<Vec<V3>> = match g {
                Geo::Curve(p, closed) => vec![closed_pts(p, *closed)],
                Geo::Curves(v) => v.iter().map(|(p, c)| closed_pts(p, *c)).collect(),
                _ => return false,
            };
            let near = |p: V3| parts.iter().map(|q| dist_poly(p, q)).fold(f64::INFINITY, f64::min);
            // каждая точка ответа — у построенной кривой, и наоборот
            pts.iter().all(|p| near(*p) < tol * 2.0) && parts.iter().flatten().all(|p| dist_poly(*p, pts) < tol * 2.0)
        }
        (Expect::Test(f), g) => (f.0)(g),
        (Expect::Area(a), Geo::Sheet(sh)) => (sh.area() - a).abs() < a * 0.02,
        (Expect::Plane(p), Geo::Plane(q, _)) => {
            // нормали могут быть любой длины: сравниваем единичные
            let (lp, lq) = (p.n.len(), q.n.len());
            if lp < 1e-12 || lq < 1e-12 {
                return false;
            }
            let (np, nq) = (p.n * (1.0 / lp), q.n * (1.0 / lq));
            let k = if np.dot(nq) < 0.0 { -1.0 } else { 1.0 };
            np.cross(nq).len() < 1e-3 && (p.d / lp - k * q.d / lq).abs() < tol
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
                x.iter().all(|(a, b)| {
                    d2(*a, y) < tol * 2.0 && d2(*b, y) < tol * 2.0 && d2(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), y) < tol * 2.0
                })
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
    /// Если пункт не решён — что построено не так (ближайший объект и насколько он
    /// отличается от ответа): «точка K в 3,2 мм от ответа: ошибка по высоте z».
    pub diag: Option<String>,
}

/// Проверить встроенное задание: исходные объекты (`given`) ответом не считаются.
#[cfg(test)]
pub fn check(task: &Task, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>) -> Vec<Verdict> {
    check_answers((task.answer)(s, g), s, g, given)
}

/// Сопоставить ожидаемые ответы с построенными объектами.
pub fn check_answers(ans: Vec<(String, Expect)>, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>) -> Vec<Verdict> {
    if ans.is_empty() {
        return vec![Verdict {
            what: "исходные данные изменены так, что у задачи нет решения".into(), ok: false, by: None, diag: None
        }];
    }
    let tol = 1.0;
    let mut used: HashSet<Id> = HashSet::new();
    ans.into_iter()
        .map(|(what, e)| {
            if let Expect::Unsupported = e {
                return Verdict {
                    what: format!("{what} (такой ответ не проверяется)"), ok: false, by: None, diag: None
                };
            }
            let hit = s
                .objects
                .iter()
                .filter(|o| !given.contains(&o.id) && !used.contains(&o.id))
                .find(|o| g.get(&o.id).is_some_and(|x| matches(&e, x, tol)));
            if let Some(o) = hit {
                used.insert(o.id);
            }
            let diag = if hit.is_none() { diagnose(&e, s, g, given, &used) } else { None };
            Verdict { what, ok: hit.is_some(), by: hit.map(|o| o.name.clone()), diag }
        })
        .collect()
}

/// Число с одним знаком после запятой: «3,2».
fn mm(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

/// Угол между направлениями в градусах (0…90).
fn angle_deg(a: V3, b: V3) -> f64 {
    let c = (a.dot(b).abs() / (a.len() * b.len()).max(1e-12)).min(1.0);
    c.acos().to_degrees()
}

/// Почему пункт ответа не засчитан: ближайший подходящий по виду построенный объект
/// и чем он отличается от ответа. `None` — сказать нечего (вид ответа не сравнивается).
pub fn diagnose(e: &Expect, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>, used: &HashSet<Id>) -> Option<String> {
    let built = || s.objects.iter().filter(|o| !given.contains(&o.id) && !used.contains(&o.id)).filter_map(|o| Some((o, g.get(&o.id)?)));
    let nearest =
        |f: &dyn Fn(&Geo) -> Option<f64>| built().filter_map(|(o, x)| f(x).map(|d| (o.name.clone(), d))).min_by(|a, b| a.1.total_cmp(&b.1));
    match e {
        Expect::Point(p) => {
            let Some((name, q)) = built()
                .filter_map(|(o, x)| x.as_point().map(|q| (o.name.clone(), q)))
                .min_by(|a, b| (a.1 - *p).len().total_cmp(&(b.1 - *p).len()))
            else {
                return Some("точка не построена".into());
            };
            let d = q - *p;
            let small = |v: f64| v.abs() < 1.0;
            let why = if small(d.x) && small(d.y) {
                " Горизонтальная проекция верна, ошибка во фронтальной — по высоте z."
            } else if small(d.x) && small(d.z) {
                " Фронтальная проекция верна, ошибка в горизонтальной — по глубине y."
            } else if small(d.x) {
                " Точка на верной линии связи, но обе проекции смещены вдоль неё."
            } else {
                ""
            };
            Some(format!(
                "ближайшая построенная точка {name} — в {} мм от ответа (Δx = {}, Δy = {}, Δz = {}).{why}",
                mm(d.len()),
                mm(d.x),
                mm(d.y),
                mm(d.z)
            ))
        }
        Expect::Line(a, b) => {
            let dir = *b - *a;
            let r = nearest(&|x| {
                let l = x.as_line()?;
                (l.d.len() > 1e-9).then(|| angle_deg(l.d, dir) * 10.0 + dist_poly(*a, &[l.p - l.d * 1e4, l.p + l.d * 1e4]))
            });
            let (name, _) = r?;
            let o = s.objects.iter().find(|o| o.name == name)?;
            let l = g.get(&o.id)?.as_line()?;
            let off = dist_poly(*a, &[l.p - l.d * 1e4, l.p + l.d * 1e4]).max(dist_poly(*b, &[l.p - l.d * 1e4, l.p + l.d * 1e4]));
            Some(format!(
                "ближайшая построенная прямая {name}: угол с ответом {}°, отходит от него до {} мм",
                mm(angle_deg(l.d, dir)),
                mm(off)
            ))
        }
        Expect::Length(want) => match nearest(&|x| match x {
            Geo::Flat(segs, _) => segs.iter().map(|(a, b)| ((b.0 - a.0).hypot(b.1 - a.1) - want).abs()).reduce(f64::min),
            _ => None,
        }) {
            Some((name, d)) => Some(format!(
                "ближайшая натуральная величина на эпюре ({name}) отличается от верной на {} мм (верная — {} мм)",
                mm(d),
                mm(*want)
            )),
            None => Some(
                "натуральная величина на эпюре не построена: нужен отрезок натуральной величины (прямоугольный треугольник, \
                 замена плоскостей или вращение)"
                    .into(),
            ),
        },
        Expect::Plane(p) => {
            let (name, _) = nearest(&|x| x.as_plane().map(|q| angle_deg(q.n, p.n)))?;
            let o = s.objects.iter().find(|o| o.name == name)?;
            let q = g.get(&o.id)?.as_plane()?;
            let a = angle_deg(q.n, p.n);
            let d = (q.d / q.n.len() * q.n.normalized().dot(p.n.normalized()).signum() - p.d / p.n.len()).abs();
            Some(if a < 0.5 {
                format!("плоскость {name} параллельна верной, но сдвинута на {} мм — проверьте, через какую точку она проходит", mm(d))
            } else {
                format!("ближайшая построенная плоскость {name} наклонена к верной на {}°", mm(a))
            })
        }
        Expect::Curve(pts) => {
            let dev = |x: &Geo| {
                let parts: Vec<Vec<V3>> = match x {
                    Geo::Curve(p, c) => vec![closed_pts(p, *c)],
                    Geo::Curves(v) => v.iter().map(|(p, c)| closed_pts(p, *c)).collect(),
                    _ => return None,
                };
                let near = |p: V3| parts.iter().map(|q| dist_poly(p, q)).fold(f64::INFINITY, f64::min);
                Some(pts.iter().map(|p| near(*p)).fold(0.0, f64::max))
            };
            match nearest(&dev) {
                Some((name, d)) => Some(format!(
                    "кривая {name} отходит от верной линии до {} мм — проверьте опорные точки (на очерках, высшую и низшую) и \
                     точки на линиях связи",
                    mm(d)
                )),
                None => Some("кривая не построена".into()),
            }
        }
        Expect::Area(want) => match nearest(&|x| match x {
            Geo::Sheet(sh) => Some((sh.area() - want).abs()),
            _ => None,
        }) {
            Some((name, d)) => Some(format!(
                "площадь развёртки {name} отличается от верной на {} % — не хватает граней или неверны длины рёбер",
                mm(d / want * 100.0)
            )),
            None => Some("развёртка не построена".into()),
        },
        Expect::Flat(_) | Expect::Test(_) | Expect::Unsupported => None,
    }
}

/// Отчёт о решении встроенного задания (JSON): условие, пункты ответа с разбором
/// ошибок, пошаговая проверка, следующий шаг и что построено. Его читают ИИ-репетитор
/// (кнопка «Спросить ИИ»), `window.projectDraft.getTaskReport()` и утилита `pd-check`.
/// Исходные данные — объекты варианта `n`, которые есть в сцене `s` (по `id`).
pub fn report(task: &Task, n: u32, s: &Scene) -> serde_json::Value {
    use serde_json::json;
    let base = variant(task, n);
    let given: HashSet<Id> = base.objects.iter().map(|o| o.id).filter(|id| s.get(*id).is_some()).collect();
    let g = s.evaluate();
    let verdict = check_answers((task.answer)(s, &g), s, &g, &given);
    let steps = check_steps(task, s, &g, &given);
    let next = steps.iter().position(|x| x.1 != Some(true));
    let built: Vec<_> = s
        .objects
        .iter()
        .filter(|o| !given.contains(&o.id))
        .map(|o| {
            let mut v = json!({ "name": o.name, "what": s.describe(&o.def) });
            if let Some(Geo::Invalid(e)) = g.get(&o.id) {
                v["error"] = json!(e);
            }
            v
        })
        .collect();
    json!({
        "task": {
            "id": task.id,
            "topic": TOPICS.get(task.topic).copied().unwrap_or(""),
            "title": task.title,
            "text": task.text,
            "hint": task.hint,
            "variant": n,
        },
        "solved": verdict.iter().all(|v| v.ok),
        "answers": verdict.iter().map(|v| json!({ "what": v.what, "ok": v.ok, "by": v.by, "diagnosis": v.diag })).collect::<Vec<_>>(),
        "steps": steps.iter().enumerate().map(|(i, (t, d))| json!({ "n": i + 1, "text": t, "done": d })).collect::<Vec<_>>(),
        "next_step": next.map(|i| json!({ "n": i + 1, "text": steps[i].0 })),
        "construction": built,
    })
}

/// Запрос ИИ-репетитору по отчёту [`report`]: роль, условие, что построено, итог
/// проверки и просьба навести на мысль, а не решать за ученика.
pub fn tutor_prompt(r: &serde_json::Value) -> String {
    let t = &r["task"];
    let st = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let mut out = String::new();
    out += "Ты — репетитор по начертательной геометрии (эпюр Монжа, обозначения по ГОСТ: A′ — горизонтальная проекция, \
            A″ — фронтальная, π₁, π₂ — плоскости проекций). Студент решает задачу в приложении Project Draft. \
            Не давай готовый ответ и не перечисляй всё решение: коротко объясни, в чём ошибка или что делать дальше, \
            и задай один наводящий вопрос. Отвечай по-русски, 3–6 предложений.\n\n";
    out += &format!("Тема: {}. Задача «{}» (вариант {}): {}\n", st(&t["topic"]), st(&t["title"]), t["variant"], st(&t["text"]));
    out += "\nЧто построил студент:\n";
    let built = r["construction"].as_array().cloned().unwrap_or_default();
    if built.is_empty() {
        out += "— пока ничего\n";
    }
    for o in built.iter().take(40) {
        out += &format!("— {}: {}", st(&o["name"]), st(&o["what"]));
        if let Some(e) = o["error"].as_str() {
            out += &format!(" (ошибка построения: {e})");
        }
        out += "\n";
    }
    out += "\nАвтоматическая проверка ответа:\n";
    for a in r["answers"].as_array().cloned().unwrap_or_default() {
        let ok = a["ok"].as_bool().unwrap_or(false);
        out += &format!("— {}: {}", st(&a["what"]), if ok { "верно" } else { "не найдено" });
        if let Some(d) = a["diagnosis"].as_str() {
            out += &format!(" — {d}");
        }
        out += "\n";
    }
    let steps = r["steps"].as_array().cloned().unwrap_or_default();
    if !steps.is_empty() {
        out += "\nХод решения (✔ — сделано по построенному):\n";
        for s in &steps {
            let mark = match s["done"].as_bool() {
                Some(true) => "✔",
                Some(false) => "✘",
                None => "·",
            };
            out += &format!("{mark} {}. {}\n", s["n"], st(&s["text"]));
        }
    }
    if r["solved"].as_bool() == Some(true) {
        out += "\nЗадача решена верно. Похвали и предложи проверить себя вопросом по теории этой темы.\n";
    } else if let Some(n) = r["next_step"].as_object() {
        out += &format!("\nСтудент сейчас на шаге {}. Помоги именно с ним.\n", n.get("n").cloned().unwrap_or_default());
    }
    out
}

/// Пошаговая проверка: для каждого шага — его подсказка и сделан ли он (`Some(true)` —
/// найден объект шага, `Some(false)` — не найден, `None` — шаг не проверяется). Шаг без
/// проверки считается сделанным, если сделан какой-нибудь следующий.
pub fn check_steps(task: &Task, s: &Scene, g: &HashMap<Id, Geo>, given: &HashSet<Id>) -> Vec<(String, Option<bool>)> {
    let tol = 1.0;
    let mut used: HashSet<Id> = HashSet::new();
    let mut out: Vec<(String, Option<bool>)> = (task.steps)(s, g)
        .into_iter()
        .map(|(text, e)| {
            let done = e.map(|e| {
                let hit = s
                    .objects
                    .iter()
                    .filter(|o| !given.contains(&o.id) && !used.contains(&o.id))
                    .find(|o| g.get(&o.id).is_some_and(|x| matches(&e, x, tol)));
                if let Some(o) = hit {
                    used.insert(o.id);
                }
                hit.is_some()
            });
            (text.to_string(), done)
        })
        .collect();
    // непроверяемые шаги перед сделанным — сделаны
    let mut later = false;
    for st in out.iter_mut().rev() {
        match st.1 {
            Some(true) => later = true,
            None if later => st.1 = Some(true),
            _ => {}
        }
    }
    out
}

/// Простой генератор псевдослучайных чисел (xorshift) для вариантов.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Вариант задания `n` (0 — исходный): координаты исходных точек сдвинуты на ±12 мм
/// (целые, в первой четверти), пока задача решается и ответ остаётся в пределах чертежа.
pub fn variant(task: &Task, n: u32) -> Scene {
    let base = (task.build)();
    if n == 0 {
        return base;
    }
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (n as u64).wrapping_mul(0x2545_F491_4F6C_DD1D));
    for _ in 0..200 {
        let mut s = base.clone();
        for o in &mut s.objects {
            if let Def::Point { p } = &mut o.def {
                let mut j = |v: f64, lo: f64| (v + (rng.next() * 24.0 - 12.0).round()).max(lo);
                // точки на π₁ (z = 0) остаются на ней: основания пирамид, конусов
                *p = V3::new(j(p.x, 5.0), j(p.y, 5.0), if p.z == 0.0 { 0.0 } else { j(p.z, 3.0) });
            }
        }
        (task.fixup)(&mut s);
        let g = s.evaluate();
        if g.values().any(|x| matches!(x, Geo::Invalid(_))) {
            continue;
        }
        let ans = (task.answer)(&s, &g);
        let inside = |p: V3| (-5.0..=170.0).contains(&p.x) && (-5.0..=120.0).contains(&p.y) && (-5.0..=120.0).contains(&p.z);
        let ok = !ans.is_empty()
            && ans.iter().all(|(_, e)| match e {
                Expect::Point(p) => inside(*p),
                Expect::Length(l) => *l > 5.0,
                Expect::Curve(c) => c.len() >= 3,
                _ => true,
            });
        if ok {
            return s;
        }
    }
    base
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
    for (i, mut x) in list.into_iter().enumerate() {
        if let Some(sc) = x.get_mut("scene") {
            Scene::migrate_json(sc).map_err(|e| format!("задание {}: {e}", i + 1))?;
        }
        let mut t: TaskFile = serde_json::from_value(x).map_err(|e| format!("задание {}: {e}", i + 1))?;
        t.scene.migrate();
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
            self.scene.objects.iter().filter(|o| closure(&self.scene, [o.id]).is_disjoint(&ans_set)).map(|o| o.id).collect()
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
            .map(|id| AnswerSpec {
                label: s.get(*id).map(|o| answer_label(s, o, given)).unwrap_or_default(),
                object: Some(name(id)),
                ..Default::default()
            })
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

    /// Варианты: другие координаты, задача решается, исходный ответ не подходит.
    #[test]
    fn variants_solvable() {
        for t in &TASKS {
            let base = (t.build)();
            let g0 = base.evaluate();
            let a0 = format!("{:?}", (t.answer)(&base, &g0));
            let mut differ = 0;
            for n in 1..=25 {
                let s = variant(t, n);
                let g = s.evaluate();
                let ans = (t.answer)(&s, &g);
                assert!(!ans.is_empty(), "{} вариант {n}: нет ответа", t.title);
                if format!("{ans:?}") != a0 {
                    differ += 1;
                }
                let v = check(t, &s, &g, &given(&s));
                assert!(v.iter().all(|x| !x.ok), "{} вариант {n}: решено без построений", t.title);
            }
            assert!(differ >= 20, "{}: варианты почти не отличаются ({differ})", t.title);
        }
        // точка A задания «горизонталь и фронталь» остаётся в плоскости
        let t = TASKS.iter().find(|t| t.title.starts_with("Горизонталь")).unwrap();
        for n in 0..10 {
            let s = variant(t, n);
            let g = s.evaluate();
            let pl = by_name(&s, &g, "α").and_then(|x| x.as_plane()).unwrap();
            assert!(dist_pl(pt(&s, &g, "A"), pl) < 1e-6);
        }
    }

    /// Пошаговая проверка: расстояние от точки до плоскости, построенное инструментами.
    #[test]
    fn steps_point_plane() {
        use crate::scene::{PlaneLineKind, RotPlane};
        let t = TASKS.iter().find(|t| t.title == "Расстояние от точки до плоскости").unwrap();
        let mut s = variant(t, 3);
        let giv = given(&s);
        let g = s.evaluate();
        let st = check_steps(t, &s, &g, &giv);
        assert_eq!(st[0].1, Some(false), "ничего не построено");
        let (a, pl, d) = (id(&s, "A"), id(&s, "α"), id(&s, "D"));
        s.add("h".into(), Def::PlaneLine { plane: pl, p: a, kind: PlaneLineKind::H });
        let g = s.evaluate();
        let st = check_steps(t, &s, &g, &giv);
        assert_eq!(st[0].1, Some(true));
        assert_eq!(st[1].1, Some(false), "следующий шаг — фронталь");
        s.add("f".into(), Def::PlaneLine { plane: pl, p: a, kind: PlaneLineKind::F });
        s.add("n".into(), Def::LinePerp { p: d, to: pl });
        let k = s.add("K".into(), Def::PointFoot { p: d, to: pl });
        let dk = s.add("DK".into(), Def::Segment { a: d, b: k });
        s.add("t".into(), Def::TrueLen { seg: dk, field: RotPlane::Main(Proj::H), flip: false });
        let g = s.evaluate();
        let st = check_steps(t, &s, &g, &giv);
        assert!(st.iter().all(|x| x.1 == Some(true)), "{st:?}");
        assert!(check(t, &s, &g, &giv).iter().all(|v| v.ok));
    }

    /// Новые задания решаются инструментами: линии плоскости, перпендикуляр к прямой,
    /// сечение пирамиды.
    #[test]
    fn new_tasks_by_tools() {
        use crate::scene::{PlaneLineKind, RotPlane};
        let find = |t: &str| TASKS.iter().find(|x| x.title == t).unwrap();
        let t = find("Горизонталь и фронталь плоскости");
        let mut s = variant(t, 5);
        let giv = given(&s);
        let (a, pl) = (id(&s, "A"), id(&s, "α"));
        s.add("h".into(), Def::PlaneLine { plane: pl, p: a, kind: PlaneLineKind::H });
        s.add("f".into(), Def::PlaneLine { plane: pl, p: a, kind: PlaneLineKind::F });
        let g = s.evaluate();
        assert!(check(t, &s, &g, &giv).iter().all(|v| v.ok), "{:?}", check(t, &s, &g, &giv));

        let t = find("Расстояние от точки до прямой");
        let mut s = variant(t, 2);
        let giv = given(&s);
        let (c, ab) = (id(&s, "C"), id(&s, "AB"));
        let m = s.add("M".into(), Def::PointFoot { p: c, to: ab });
        let cm = s.add("CM".into(), Def::Segment { a: c, b: m });
        s.add("t".into(), Def::TrueLen { seg: cm, field: RotPlane::Main(Proj::V), flip: false });
        let g = s.evaluate();
        assert!(check(t, &s, &g, &giv).iter().all(|v| v.ok));
        let st = check_steps(t, &s, &g, &giv);
        assert_eq!(st[1].1, Some(true), "точка M");

        let t = find("Сечение пирамиды плоскостью");
        let mut s = variant(t, 7);
        let giv = given(&s);
        let (f, pl) = (id(&s, "Φ"), id(&s, "α"));
        s.add("m".into(), Def::SurfSection { surf: f, plane: pl });
        let g = s.evaluate();
        assert!(check(t, &s, &g, &giv).iter().all(|v| v.ok));
    }

    #[test]
    fn solved_by_tools() {
        // 1: вспомогательная плоскость и две прямые
        let t = task_by_id("line-plane").unwrap();
        let mut s = (t.build)();
        let giv = given(&s);
        let (d, a) = (id(&s, "d"), id(&s, "α"));
        let sg = s.add("Σ".into(), Def::PlaneProj { kind: ProjKind::Horizontal, line: d });
        let m = s.add("m".into(), Def::LinePP { a, b: sg });
        s.add("K".into(), Def::PointLL { a: d, b: m });
        let v = check(t, &s, &s.evaluate(), &giv);
        assert!(v[0].ok && v[0].by.as_deref() == Some("K"), "{v:?}");

        // 2: прямоугольный треугольник
        let t = task_by_id("true-length").unwrap();
        let mut s = (t.build)();
        let giv = given(&s);
        let ab = id(&s, "AB");
        s.add("t".into(), Def::TrueLen { seg: ab, field: crate::scene::RotPlane::Main(Proj::H), flip: false });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 3: линия пересечения
        let t = task_by_id("two-planes").unwrap();
        let mut s = (t.build)();
        let giv = given(&s);
        let (a, b) = (id(&s, "α"), id(&s, "β"));
        s.add("m".into(), Def::LinePP { a, b });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 4: точка с неверной высотой не подходит, с верной — подходит
        let t = task_by_id("point-in-plane").unwrap();
        let mut s = (t.build)();
        let giv = given(&s);
        s.add("K".into(), Def::Point { p: V3::new(K_XY.0, K_XY.1, 0.0) });
        assert!(!check(t, &s, &s.evaluate(), &giv)[0].ok);
        let g = s.evaluate();
        let Expect::Point(k) = (t.answer)(&s, &g)[0].1.clone() else { panic!() };
        s.add("K₁".into(), Def::Point { p: k });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 5: сечение
        let t = task_by_id("cone-section").unwrap();
        let mut s = (t.build)();
        let giv = given(&s);
        let (c, p) = (id(&s, "Λ"), id(&s, "α"));
        s.add("m".into(), Def::SurfSection { surf: c, plane: p });
        assert!(check(t, &s, &s.evaluate(), &giv)[0].ok);

        // 6: обе точки на сфере
        let t = task_by_id("sphere-line").unwrap();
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
        let t = task_by_id("pyramid-unfold").unwrap();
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

    /// Разбор ошибок: точка с неверной высотой, отчёт и запрос репетитору.
    #[test]
    fn diagnosis_and_report() {
        let t = task_by_id("point-in-plane").unwrap();
        let mut s = variant(t, 2);
        let g = s.evaluate();
        let Expect::Point(k) = (t.answer)(&s, &g)[0].1.clone() else { panic!() };
        s.add("K".into(), Def::Point { p: k + V3::new(0.0, 0.0, 4.0) });
        let r = report(t, 2, &s);
        assert_eq!(r["solved"], false);
        let d = r["answers"][0]["diagnosis"].as_str().unwrap();
        assert!(d.contains("K") && d.contains("4,0") && d.contains("по высоте z"), "{d}");
        assert_eq!(r["construction"].as_array().unwrap().len(), 1);
        let p = tutor_prompt(&r);
        assert!(p.contains("Точка в плоскости") && p.contains("по высоте z") && p.contains("наводящий вопрос"), "{p}");
        // верное решение
        s.add("K₁".into(), Def::Point { p: k });
        let r = report(t, 2, &s);
        assert_eq!(r["solved"], true, "{r}");
        assert!(tutor_prompt(&r).contains("решена верно"));
        // не построено ничего: подсказка о натуральной величине
        let t = task_by_id("true-length").unwrap();
        let r = report(t, 0, &variant(t, 0));
        assert!(r["answers"][0]["diagnosis"].as_str().unwrap().contains("не построена"), "{r}");
        assert_eq!(r["next_step"]["n"], 1);
        // плоскость параллельна верной, но не через ту точку
        let t = task_by_id("parallel-plane").unwrap();
        let mut s = variant(t, 0);
        let (a, al) = (id(&s, "A"), id(&s, "α"));
        s.add("β".into(), Def::PlanePar { p: a, plane: al });
        let r = report(t, 0, &s);
        assert!(r["answers"][0]["diagnosis"].as_str().unwrap().contains("параллельна верной"), "{r}");
    }

    /// Банк задач: у каждой темы есть задания, имена (id) уникальны, задания идут по темам.
    #[test]
    fn bank_by_topics() {
        let ids: HashSet<&str> = TASKS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), TASKS.len(), "id повторяются");
        assert!(TASKS.windows(2).all(|w| w[0].topic <= w[1].topic), "задания не по порядку тем");
        for (k, topic) in TOPICS.iter().enumerate() {
            assert!(TASKS.iter().filter(|t| t.topic == k).count() >= 3, "мало заданий в теме «{topic}»");
        }
        assert!(TASKS.iter().all(|t| t.id.chars().all(|c| c.is_ascii_lowercase() || c == '-')));
    }

    /// Новые задания банка решаются инструментами (в вариантах тоже), а пошаговая
    /// проверка доходит до конца.
    #[test]
    fn bank_solved_by_tools() {
        use crate::scene::{InterMethod, PlaneLineKind, RotPlane};
        let solve = |tid: &str, n: u32, build: &dyn Fn(&mut Scene)| {
            let t = task_by_id(tid).unwrap();
            let mut s = variant(t, n);
            let giv = given(&s);
            let g = s.evaluate();
            assert!(check(t, &s, &g, &giv).iter().all(|v| !v.ok), "{tid}: решено без построений");
            build(&mut s);
            let g = s.evaluate();
            let v = check(t, &s, &g, &giv);
            assert!(v.iter().all(|v| v.ok), "{tid} вариант {n}: {v:?}");
            check_steps(t, &s, &g, &giv)
        };
        for n in [0, 3, 11] {
            solve("line-traces", n, &|s| {
                let ab = id(s, "AB");
                let h = s.add("π₁".into(), Def::PlaneLevel { axis: Axis::Z, value: 0.0 });
                let v = s.add("π₂".into(), Def::PlaneLevel { axis: Axis::Y, value: 0.0 });
                s.add("M".into(), Def::PointLP { line: ab, plane: h });
                s.add("N".into(), Def::PointLP { line: ab, plane: v });
            });
            solve("divide-segment", n, &|s| {
                let g = s.evaluate();
                let (a, b) = (pt(s, &g, "A"), pt(s, &g, "B"));
                s.add("C".into(), Def::Point { p: a + (b - a) * 0.4 });
            });
            let st = solve("plane-traces", n, &|s| {
                let al = id(s, "α");
                let h = s.add("π₁".into(), Def::PlaneLevel { axis: Axis::Z, value: 0.0 });
                let v = s.add("π₂".into(), Def::PlaneLevel { axis: Axis::Y, value: 0.0 });
                s.add("h₀".into(), Def::LinePP { a: al, b: h });
                s.add("f₀".into(), Def::LinePP { a: al, b: v });
            });
            assert_eq!(st[2].1, Some(true), "plane-traces: {st:?}");
            solve("parallel-plane", n, &|s| {
                let (d, al) = (id(s, "D"), id(s, "α"));
                s.add("β".into(), Def::PlanePar { p: d, plane: al });
            });
            let st = solve("perpendicular-plane", n, &|s| {
                let (c, ab) = (id(s, "C"), id(s, "AB"));
                s.add("γ".into(), Def::PlanePerp { p: c, line: ab });
            });
            assert!(st.iter().any(|x| x.1 == Some(true)), "{st:?}");
            let st = solve("plane-parallel-to-line", n, &|s| {
                let (a, ln, b) = (id(s, "A"), id(s, "a"), id(s, "b"));
                let m = s.add("m".into(), Def::LinePar { p: a, line: b });
                s.add("α".into(), Def::PlaneLL { a: ln, b: m });
            });
            assert!(st.iter().all(|x| x.1 == Some(true)), "{st:?}");
            let st = solve("parallel-lines-distance", n, &|s| {
                let (c, a) = (id(s, "C"), id(s, "a"));
                let pl = s.add("γ".into(), Def::PlanePerp { p: c, line: a });
                let m = s.add("M".into(), Def::PointLP { line: a, plane: pl });
                let cm = s.add("CM".into(), Def::Segment { a: c, b: m });
                s.add("t".into(), Def::TrueLen { seg: cm, field: RotPlane::Main(Proj::H), flip: false });
            });
            assert!(st.iter().all(|x| x.1 == Some(true)), "{st:?}");
            solve("cone-point", n, &|s| {
                let c = id(s, "Λ");
                s.add("K".into(), Def::PointSurf { surf: c, proj: Proj::H, uv: KC_XY, back: false });
            });
            solve("sphere-section", n, &|s| {
                let (sp, al) = (id(s, "Σ"), id(s, "α"));
                s.add("m".into(), Def::SurfSection { surf: sp, plane: al });
            });
            solve("cone-line", n, &|s| {
                let (d, c) = (id(s, "d"), id(s, "Λ"));
                s.add("M".into(), Def::PointLS { line: d, surf: c, index: 0 });
                s.add("N".into(), Def::PointLS { line: d, surf: c, index: 1 });
            });
            solve("sphere-cylinder", n, &|s| {
                let (a, b) = (id(s, "Σ"), id(s, "Φ"));
                s.add("m".into(), Def::SurfInter { a, b, method: InterMethod::Planes(Axis::Z), meds: 4, step: 0 });
            });
            for (tid, solid) in [("prism-unfold", "Ψ"), ("cone-unfold", "Λ")] {
                solve(tid, n, &|s| {
                    let p = id(s, solid);
                    let u = s.add("Φ₀".into(), Def::Unfold { solid: p, at: [0.0, 0.0] });
                    let _ = s.place_unfold(u);
                });
            }
        }
        // неверная точка деления не засчитывается
        let t = task_by_id("divide-segment").unwrap();
        let mut s = variant(t, 0);
        let giv = given(&s);
        let g = s.evaluate();
        let (a, b) = (pt(&s, &g, "A"), pt(&s, &g, "B"));
        s.add("C".into(), Def::Point { p: a + (b - a) * 0.5 });
        assert!(!check(t, &s, &s.evaluate(), &giv)[0].ok);
        let _ = PlaneLineKind::H;
    }
}
