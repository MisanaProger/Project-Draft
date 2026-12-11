//! Способы посредников для построения линии пересечения двух поверхностей.
//!
//! Посредник (плоскость, сфера) рассекает обе поверхности по простым линиям
//! (окружностям, прямым); точки пересечения этих линий — точки искомой линии.
//! Сечения считаются по сеткам поверхностей, а сами точки берутся на уже
//! найденной линии пересечения, поэтому лежат на ней точно.
//!
//! Способы:
//! * плоскости уровня (горизонтальные, фронтальные, профильные);
//! * концентрические сферы — центр в точке пересечения осей поверхностей вращения;
//! * эксцентрические сферы — тор и поверхность вращения, ось которой лежит в
//!   плоскости симметрии тора: сфера проходит через окружность тора, центр — на оси;
//! * частный случай — одна поверхность проецирующая: проекция линии на одно поле
//!   уже есть (очерк), остальные проекции точек — по принадлежности другой поверхности;
//! * пучок плоскостей через прямую, соединяющую вершины конусов (пирамид), или
//!   плоскости, параллельные образующим цилиндров (призм): сечения — образующие;
//! * рёбра и грани — для многогранников: точки, где рёбра одного тела пересекают другое.
//!
//! К любому способу добавляются опорные точки на очерках (π₁, π₂) — в них меняется
//! видимость линии, — а для двух поверхностей вращения, описанных около общей
//! сферы, распознаётся случай теоремы Монжа.

use crate::geom::{Line3, LineLineResult, Plane3, V3, intersect_line_plane, intersect_lines, intersect_planes};
use crate::scene::{Axis, Def, Geo, Id, InterMethod, Scene, axis_vec, fmt};
use crate::sections::{Polylines, Tri, line_hits, slice, slice_by, solid_tris};
use crate::surfaces::SurfGeo;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Посредник.
#[derive(Clone, Copy, Debug)]
pub enum Med {
    Plane(Plane3),
    Sphere(V3, f64),
    /// Не посредник — очерк в поле с нормалью `n`: точки, где линия пересечения
    /// касается очерковых линий поверхностей.
    Outline(#[allow(dead_code)] V3),
}

impl Med {
    /// Неявная функция посредника: 0 на нём, знак — сторона.
    pub fn f(&self, p: V3) -> f64 {
        match *self {
            Med::Plane(pl) => pl.signed_dist(p),
            Med::Sphere(c, r) => (p - c).len() - r,
            Med::Outline(_) => 0.0,
        }
    }
}

/// Шаг построения: посредник, его сечения обеих поверхностей и общие точки.
pub struct Step {
    pub med: Med,
    /// Имя посредника (Γ₁, Σ₂…); у очерка — пустое.
    pub name: String,
    pub sec_a: Polylines,
    pub sec_b: Polylines,
    pub pts: Vec<V3>,
    /// Опорные точки: крайние, на очерках, на рёбрах.
    pub key: bool,
    /// Посредник и сечения показываются только в поле с этой нормалью.
    pub field: Option<V3>,
    /// Вспомогательные отрезки шага: следы плоскостей пучка, линии центров сфер…
    pub aux: Vec<(V3, V3)>,
    /// Собственный центр сферы-посредника (эксцентрические сферы).
    pub center: Option<V3>,
    /// Пояснение шага (без списка точек).
    pub what: String,
    /// Значение параметра семейства посредников (уровень, радиус, угол).
    pub level: f64,
}

impl Step {
    fn new(med: Med, sec_a: Polylines, sec_b: Polylines, pts: Vec<V3>, key: bool) -> Step {
        Step {
            med,
            name: String::new(),
            sec_a,
            sec_b,
            pts,
            key,
            field: None,
            aux: Vec::new(),
            center: None,
            what: String::new(),
            level: 0.0,
        }
    }
}

/// Случай теоремы Монжа: обе поверхности описаны около сферы (`c`, `r`), линия
/// пересечения распадается на две плоские кривые; в поле с нормалью `field`
/// (∥ плоскости осей) они проецируются отрезками `segs`.
pub struct Monge {
    pub c: V3,
    pub r: f64,
    pub field: V3,
    pub segs: Vec<(V3, V3)>,
}

/// Построение линии пересечения способом посредников.
pub struct Build {
    /// Способ, которым построено (`Auto` уже раскрыт).
    pub method: InterMethod,
    pub steps: Vec<Step>,
    /// Центр концентрических сфер.
    pub center: Option<V3>,
    /// Замечание к построению.
    pub note: Option<String>,
    /// Вспомогательные линии всего построения: прямая пучка, ось…
    pub aux: Vec<(V3, V3)>,
    /// Именованные вспомогательные точки (след прямой пучка…).
    pub marks: Vec<(V3, String)>,
    pub monge: Option<Monge>,
}

impl Build {
    /// Номер первой точки шага `k` (точки нумеруются подряд, с 1).
    pub fn first_point(&self, k: usize) -> usize {
        1 + self.steps[..k.min(self.steps.len())].iter().map(|s| s.pts.len()).sum::<usize>()
    }
}

/// Число нижними индексами: 12 → «₁₂».
pub fn sub_num(n: usize) -> String {
    n.to_string().chars().map(|c| crate::view2d::subscript(c as u8 - b'0')).collect()
}

/// Кратко — для описания объекта.
pub fn method_short(m: InterMethod) -> &'static str {
    match m {
        InterMethod::None => "",
        InterMethod::Auto => "способ посредников",
        InterMethod::Planes(Axis::Z) => "горизонтальные плоскости-посредники",
        InterMethod::Planes(Axis::Y) => "фронтальные плоскости-посредники",
        InterMethod::Planes(Axis::X) => "профильные плоскости-посредники",
        InterMethod::Spheres => "концентрические сферы-посредники",
        InterMethod::Eccentric => "эксцентрические сферы-посредники",
        InterMethod::Projecting => "проецирующая поверхность",
        InterMethod::Pencil => "пучок плоскостей-посредников",
        InterMethod::Edges => "способ рёбер",
    }
}

/// Для списка выбора способа.
pub fn method_title(m: InterMethod) -> &'static str {
    match m {
        InterMethod::None => "не показывать",
        InterMethod::Auto => "подобрать автоматически",
        InterMethod::Planes(Axis::Z) => "горизонтальные плоскости уровня",
        InterMethod::Planes(Axis::Y) => "фронтальные плоскости уровня",
        InterMethod::Planes(Axis::X) => "профильные плоскости уровня",
        InterMethod::Spheres => "концентрические сферы",
        InterMethod::Eccentric => "эксцентрические сферы",
        InterMethod::Projecting => "проецирующая поверхность (частный случай)",
        InterMethod::Pencil => "пучок плоскостей через вершины",
        InterMethod::Edges => "рёбра и грани (многогранники)",
    }
}

pub const METHODS: [InterMethod; 10] = [
    InterMethod::None,
    InterMethod::Auto,
    InterMethod::Planes(Axis::Z),
    InterMethod::Planes(Axis::Y),
    InterMethod::Planes(Axis::X),
    InterMethod::Spheres,
    InterMethod::Eccentric,
    InterMethod::Projecting,
    InterMethod::Pencil,
    InterMethod::Edges,
];

// ---------------------------------------------------------------- свойства поверхностей

/// Ось поверхности вращения или центр сферы.
#[derive(Clone, Copy, Debug)]
pub enum Axial {
    Center(V3),
    /// Ось; `cyl` — цилиндр (образующие параллельны оси).
    Axis {
        line: Line3,
        cyl: bool,
    },
}

/// Окружность, заданная замкнутой ломаной: (центр, нормаль, радиус).
pub fn circle_of(pts: &[V3], tol: f64) -> Option<(V3, V3, f64)> {
    let n = pts.len();
    if n < 6 {
        return None;
    }
    let (c, nrm, r) = crate::surfaces::circumcircle(pts[0], pts[n / 3], pts[2 * n / 3])?;
    let ok = pts.iter().all(|p| ((*p - c).len() - r).abs() <= tol * r && (*p - c).dot(nrm).abs() <= tol * r);
    ok.then_some((c, nrm, r))
}

fn parallel(a: V3, b: V3) -> bool {
    a.normalized().cross(b.normalized()).len() < 1e-6
}

fn name(scene: &Scene, id: Id) -> String {
    scene.get(id).map(|o| o.name.clone()).unwrap_or_else(|| "?".into())
}

fn pt(geo: &HashMap<Id, Geo>, i: Id) -> Option<V3> {
    geo.get(&i).and_then(|g| g.as_point())
}

/// Ось или центр поверхности `id`, если это поверхность вращения
/// (сфера, тор, прямой круговой цилиндр и конус, эллипсоид вращения…).
pub fn axial(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<Axial> {
    let pt = |i: Id| pt(geo, i);
    let circ = |i: Id| match geo.get(&i) {
        Some(Geo::Curve(p, true)) => circle_of(p, 1e-6),
        _ => None,
    };
    let axis = |p: V3, d: V3, cyl: bool| Some(Axial::Axis { line: Line3 { p, d: d.normalized() }, cyl });
    match scene.get(id)?.def {
        Def::Sphere { c, .. } | Def::SphereCP { c, .. } => Some(Axial::Center(pt(c)?)),
        Def::Ellipsoid { c, rx, ry, rz } => {
            let c = pt(c)?;
            let eq = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (a.abs() + b.abs());
            match (eq(rx, ry), eq(ry, rz), eq(rx, rz)) {
                (true, true, _) => Some(Axial::Center(c)),
                (true, _, _) => axis(c, V3::Z, false),
                (_, true, _) => axis(c, V3::X, false),
                (_, _, true) => axis(c, V3::Y, false),
                _ => None,
            }
        }
        Def::Torus { c, axis: ax, .. } => axis(pt(c)?, axis_vec(ax), false),
        Def::SurfRev { axis: ax, .. } => {
            let l = geo.get(&ax)?.as_line()?;
            axis(l.p, l.d, false)
        }
        Def::SurfCyl { dir, genr, .. } => {
            let (c, n, _) = circ(dir)?;
            let d = geo.get(&genr)?.as_line()?.d;
            if parallel(d, n) { axis(c, n, true) } else { None }
        }
        Def::SurfCone { dir, apex } => {
            let (c, n, _) = circ(dir)?;
            let v = pt(apex)? - c;
            if v.len() > 1e-9 && parallel(v, n) { axis(c, n, false) } else { None }
        }
        _ => None,
    }
}

/// Коническая (вершина) или цилиндрическая (направление образующих) поверхность:
/// конус, пирамида, цилиндр, призма — с любой направляющей.
#[derive(Clone, Copy, Debug)]
enum Conic {
    Apex(V3),
    Dir(V3),
}

fn conic(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<Conic> {
    match &scene.get(id)?.def {
        Def::SurfCone { apex, .. } | Def::Pyramid { apex, .. } => Some(Conic::Apex(pt(geo, *apex)?)),
        Def::SurfCyl { genr, .. } => Some(Conic::Dir(geo.get(genr)?.as_line()?.d.normalized())),
        Def::Prism { base, top } => Some(Conic::Dir((pt(geo, *top)? - pt(geo, *base.first()?)?).normalized())),
        _ => None,
    }
}

/// Проецирующая поверхность: цилиндр или призма с образующими ⊥ плоскости
/// проекций; возвращает нормаль этой плоскости.
fn projecting(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<V3> {
    match conic(scene, geo, id)? {
        Conic::Dir(d) => [V3::Z, V3::Y, V3::X].into_iter().find(|e| parallel(d, *e)),
        Conic::Apex(_) => None,
    }
}

/// Тор: (центр, ось, R, r).
fn torus(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<(V3, V3, f64, f64)> {
    match scene.get(id)?.def {
        Def::Torus { c, axis, big, small } => Some((pt(geo, c)?, axis_vec(axis), big, small)),
        _ => None,
    }
}

fn field_name(e: V3) -> &'static str {
    if parallel(e, V3::Z) {
        "π₁"
    } else if parallel(e, V3::Y) {
        "π₂"
    } else {
        "π₃"
    }
}

/// Центр концентрических сфер — точка пересечения осей поверхностей вращения.
pub fn sphere_center(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id) -> Result<V3, String> {
    let ax = |i: Id| axial(scene, geo, i).ok_or_else(|| format!("{} — не поверхность вращения: ось не найдена", name(scene, i)));
    let (xa, xb) = (ax(a)?, ax(b)?);
    let tol = |p: V3| 1e-6 * (1.0 + p.len());
    match (xa, xb) {
        (Axial::Center(_), Axial::Center(_)) => {
            Err("две сферы пересекаются по окружности в плоскости, ⊥ линии центров, — сферы-посредники не нужны".into())
        }
        (Axial::Center(c), Axial::Axis { line, .. }) | (Axial::Axis { line, .. }, Axial::Center(c)) => {
            let off = (c - line.p).cross(line.d).len();
            if off <= tol(c) {
                Ok(c)
            } else {
                Err("центр сферы не лежит на оси другой поверхности — концентрические сферы неприменимы".into())
            }
        }
        (Axial::Axis { line: l1, .. }, Axial::Axis { line: l2, .. }) => match intersect_lines(l1, l2, tol(l1.p)) {
            LineLineResult::Point(p) => Ok(p),
            LineLineResult::Parallel => {
                Err("оси поверхностей параллельны — концентрические сферы неприменимы (подойдут плоскости, ⊥ осям)".into())
            }
            LineLineResult::Skew(_) => Err("оси поверхностей скрещиваются — концентрические сферы неприменимы".into()),
        },
    }
}

/// Поле, в котором видны сферы-посредники: плоскость осей ему параллельна.
fn axes_field(xa: Option<Axial>, xb: Option<Axial>) -> (Option<V3>, Option<String>) {
    let fields = [V3::Y, V3::Z, V3::X];
    match (xa, xb) {
        (Some(Axial::Axis { line: l1, .. }), Some(Axial::Axis { line: l2, .. })) => {
            let n = l1.d.cross(l2.d);
            match fields.iter().find(|e| parallel(n, **e)) {
                Some(e) => (Some(*e), None),
                None => (
                    None,
                    Some(
                        "плоскость осей не параллельна плоскостям проекций: сечения сферами проецируются \
                         эллипсами — удобнее сначала заменить плоскости проекций"
                            .to_string(),
                    ),
                ),
            }
        }
        (Some(Axial::Axis { line, .. }), _) | (_, Some(Axial::Axis { line, .. })) => {
            (fields.iter().find(|e| e.dot(line.d).abs() < 1e-6).copied(), None)
        }
        _ => (None, None),
    }
}

/// Плоскости, ⊥ `n`, рассекают поверхность по окружностям или прямым.
fn simple_for(x: Option<Axial>, n: V3) -> bool {
    match x {
        Some(Axial::Center(_)) => true,
        // ⊥ оси — окружности; цилиндр плоскостью ∥ оси — по образующим
        Some(Axial::Axis { line, cyl }) => parallel(line.d, n) || (cyl && line.d.dot(n).abs() < 1e-6),
        None => false,
    }
}

/// Тор и поверхность вращения, ось которой лежит в плоскости симметрии тора.
fn eccentric_pair(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id) -> Result<(Id, Id, Line3), String> {
    let (t, o) = if torus(scene, geo, a).is_some() {
        (a, b)
    } else if torus(scene, geo, b).is_some() {
        (b, a)
    } else {
        return Err("эксцентрические сферы — для тора и поверхности вращения".into());
    };
    let (c, ax, _, _) = torus(scene, geo, t).unwrap();
    let Some(Axial::Axis { line, .. }) = axial(scene, geo, o) else {
        return Err(format!("{} — не поверхность вращения: ось не найдена", name(scene, o)));
    };
    if (line.p - c).dot(ax).abs() > 1e-6 * (1.0 + c.len()) || line.d.dot(ax).abs() > 1e-6 {
        return Err(format!(
            "ось {} не лежит в плоскости симметрии тора {} — эксцентрические сферы неприменимы",
            name(scene, o),
            name(scene, t)
        ));
    }
    Ok((t, o, line))
}

/// Подходящий способ.
pub fn suggest(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id) -> InterMethod {
    let poly = |i: Id| matches!(geo.get(&i), Some(Geo::Poly(_)));
    if poly(a) || poly(b) {
        return InterMethod::Edges;
    }
    if projecting(scene, geo, a).is_some() || projecting(scene, geo, b).is_some() {
        return InterMethod::Projecting;
    }
    let (xa, xb) = (axial(scene, geo, a), axial(scene, geo, b));
    for ax in [Axis::Z, Axis::Y, Axis::X] {
        if simple_for(xa, axis_vec(ax)) && simple_for(xb, axis_vec(ax)) {
            return InterMethod::Planes(ax);
        }
    }
    if sphere_center(scene, geo, a, b).is_ok() {
        InterMethod::Spheres
    } else if eccentric_pair(scene, geo, a, b).is_ok() {
        InterMethod::Eccentric
    } else if conic(scene, geo, a).is_some() && conic(scene, geo, b).is_some() {
        InterMethod::Pencil
    } else {
        InterMethod::Planes(Axis::Z)
    }
}

// ---------------------------------------------------------------- построение

/// Построение для линии пересечения `id`, если у неё выбран способ.
pub fn for_object(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<Rc<Result<Build, String>>> {
    let Def::SurfInter { a, b, method, meds, .. } = scene.get(id)?.def else { return None };
    if method == InterMethod::None {
        return None;
    }
    Some(build(scene, geo, id, a, b, method, meds))
}

/// Построение линии пересечения `id` поверхностей `a` и `b` способом `method`
/// с `meds` промежуточными посредниками (опорные добавляются сверх них).
/// Результат запоминается: пересчёт — только при изменении поверхностей.
pub fn build(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id, a: Id, b: Id, method: InterMethod, meds: usize) -> Rc<Result<Build, String>> {
    let tris = |i: Id| geo.get(&i).and_then(solid_tris);
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{method:?}").hash(&mut h);
        meds.hash(&mut h);
        (name(scene, a), name(scene, b)).hash(&mut h);
        for t in [tris(a), tris(b)].iter().flatten() {
            t.len().hash(&mut h);
            for p in t.iter().flatten() {
                (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
            }
        }
        if let Some(Geo::Curves(c)) = geo.get(&id) {
            for p in c.iter().flat_map(|x| &x.0) {
                (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
            }
        }
        h.finish()
    };
    thread_local! {
        static CACHE: RefCell<HashMap<u64, Rc<Result<Build, String>>>> = RefCell::new(HashMap::new());
    }
    if let Some(r) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return r;
    }
    let r = Rc::new(compute(scene, geo, id, a, b, method, meds));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 32 {
            c.clear();
        }
        c.insert(key, r.clone());
    });
    r
}

/// Общие данные построителей.
struct Ctx<'a> {
    ta: Vec<Tri>,
    tb: Vec<Tri>,
    curve: &'a Polylines,
    na: String,
    nb: String,
    meds: usize,
    /// Допуск совпадения точек.
    ptol: f64,
}

fn compute(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id, a: Id, b: Id, method: InterMethod, meds: usize) -> Result<Build, String> {
    let Some(Geo::Curves(curve)) = geo.get(&id) else {
        return Err("линия пересечения не построена".into());
    };
    let tris = |i: Id| geo.get(&i).and_then(solid_tris).ok_or_else(|| format!("{} не определена", name(scene, i)));
    let all: Vec<V3> = curve.iter().flat_map(|c| c.0.iter().copied()).collect();
    let Some(first) = all.first() else { return Err("линия пересечения пуста".into()) };
    let (lo, hi) = all.iter().fold((*first, *first), |(l, h), p| (l.min(*p), h.max(*p)));
    let cx = Ctx { ta: tris(a)?, tb: tris(b)?, curve, na: name(scene, a), nb: name(scene, b), meds, ptol: 1e-3 * (1.0 + (hi - lo).len()) };
    let method = if method == InterMethod::Auto { suggest(scene, geo, a, b) } else { method };
    let mut bd = Build { method, steps: Vec::new(), center: None, note: None, aux: Vec::new(), marks: Vec::new(), monge: None };
    match method {
        InterMethod::Planes(ax) => bd.steps = planes(&cx, axis_vec(ax), None, |_| true),
        InterMethod::Spheres => spheres(scene, geo, a, b, &cx, &mut bd)?,
        InterMethod::Eccentric => eccentric(scene, geo, a, b, &cx, &mut bd)?,
        InterMethod::Projecting => projecting_case(scene, geo, a, b, &cx, &mut bd)?,
        InterMethod::Pencil => pencil(scene, geo, a, b, &cx, &mut bd)?,
        InterMethod::Edges => edges(scene, geo, a, b, &cx, &mut bd)?,
        InterMethod::None | InterMethod::Auto => return Err("способ не выбран".into()),
    }
    // опорные точки на очерках — после опорных посредников
    if method != InterMethod::Edges {
        let have: Vec<V3> = bd.steps.iter().flat_map(|s| s.pts.iter().copied()).collect();
        let outl = outline_steps(geo, a, b, &cx, &have);
        let at = bd.steps.iter().take_while(|s| s.key).count();
        bd.steps.splice(at..at, outl);
    }
    // имена посредников по порядку
    let letter = if matches!(method, InterMethod::Spheres | InterMethod::Eccentric) { "Σ" } else { "Γ" };
    let mut k = 0;
    for s in &mut bd.steps {
        if !matches!(s.med, Med::Outline(_)) {
            k += 1;
            s.name = format!("{letter}{}", sub_num(k));
            s.what = s.what.replace("{M}", &s.name);
        }
    }
    bd.monge = monge(scene, geo, a, b, &cx);
    Ok(bd)
}

fn push_unique(v: &mut Vec<V3>, p: V3, tol: f64) {
    if !v.iter().any(|q| (*q - p).len() <= tol) {
        v.push(p);
    }
}

/// Уровень функции на линии: (значение, опорный, крайние точки на нём).
type Level = (f64, bool, Vec<V3>);

/// Уровни функции `g` на линии: опорные — крайние точки каждой части,
/// промежуточные — `mids` или `meds` равномерно между крайними значениями.
/// `desc` — от больших значений к меньшим.
fn plan(cx: &Ctx, g: &dyn Fn(V3) -> f64, desc: bool, mids: Option<Vec<f64>>) -> Vec<Level> {
    let all: Vec<V3> = cx.curve.iter().flat_map(|c| c.0.iter().copied()).collect();
    let Some(first) = all.first() else { return Vec::new() };
    let (lo, hi) = all.iter().fold((g(*first), g(*first)), |(l, h), p| (l.min(g(*p)), h.max(g(*p))));
    let span = hi - lo;
    let vtol = 1e-3 * span.max(1e-12);
    let mut levels: Vec<Level> = Vec::new();
    for (pts, _) in cx.curve {
        let Some(p0) = pts.first() else { continue };
        let (pmin, pmax) = pts.iter().fold((*p0, *p0), |(l, h), p| (if g(*p) < g(l) { *p } else { l }, if g(*p) > g(h) { *p } else { h }));
        for p in [pmin, pmax] {
            let v = g(p);
            match levels.iter_mut().find(|l| (l.0 - v).abs() <= vtol) {
                Some(l) => push_unique(&mut l.2, p, cx.ptol),
                None => levels.push((v, true, vec![p])),
            }
        }
    }
    let sort = |l: &mut Vec<Level>| l.sort_by(|a, b| if desc { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
    sort(&mut levels);
    if span > vtol {
        let vals = mids.unwrap_or_else(|| {
            // промежуточные — по участкам, занятым частями линии (без пустых промежутков)
            let mut ranges: Vec<(f64, f64)> = cx
                .curve
                .iter()
                .filter(|c| !c.0.is_empty())
                .map(|c| c.0.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(g(*p)), h.max(g(*p)))))
                .collect();
            ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f64, f64)> = Vec::new();
            for r in ranges {
                match merged.last_mut() {
                    Some(m) if r.0 <= m.1 => m.1 = m.1.max(r.1),
                    _ => merged.push(r),
                }
            }
            let total: f64 = merged.iter().map(|r| r.1 - r.0).sum::<f64>().max(1e-12);
            let mut v = Vec::new();
            for (l0, l1) in merged {
                let k = ((cx.meds as f64) * (l1 - l0) / total).round().max(1.0) as usize;
                v.extend((1..=k).map(|i| l0 + (l1 - l0) * i as f64 / (k + 1) as f64));
            }
            v
        });
        let mut mid: Vec<Level> = Vec::new();
        for v in vals {
            if !levels.iter().chain(&mid).any(|l| (l.0 - v).abs() <= 10.0 * vtol) {
                mid.push((v, false, Vec::new()));
            }
        }
        sort(&mut mid);
        levels.extend(mid);
    }
    levels
}

/// Шаги по уровням: посредник `mk(v)` и точки линии, где `g = v`.
/// `period` — у угловой `g` (переход через разрыв не считается пересечением).
fn make_steps(cx: &Ctx, g: &dyn Fn(V3) -> f64, period: Option<f64>, levels: Vec<Level>, mk: &dyn Fn(f64) -> Option<Med>) -> Vec<Step> {
    let mut out = Vec::new();
    for (v, key, extreme) in levels {
        let Some(med) = mk(v) else { continue };
        let mut pts = extreme;
        for (line, closed) in cx.curve {
            let n = line.len();
            let cnt = if *closed { n } else { n.saturating_sub(1) };
            for j in 0..cnt {
                let (p, q) = (line[j], line[(j + 1) % n]);
                let (gp, gq) = (g(p), g(q));
                if period.is_some_and(|t| (gp - gq).abs() > t / 2.0) {
                    continue;
                }
                let (fp, fq) = (gp - v, gq - v);
                if (fp < 0.0) != (fq < 0.0) {
                    push_unique(&mut pts, p + (q - p) * (fp / (fp - fq)), cx.ptol);
                }
            }
        }
        if !key && pts.is_empty() {
            continue;
        }
        let f = |p: V3| med.f(p);
        let mut s = Step::new(med, slice_by(&cx.ta, f), slice_by(&cx.tb, f), pts, key);
        s.level = v;
        out.push(s);
    }
    out
}

/// Угловая функция без разрыва на линии: сдвиг начала отсчёта в самый большой
/// промежуток между значениями.
fn unwrap_angle(cx: &Ctx, g: &dyn Fn(V3) -> f64, period: f64) -> f64 {
    let mut a: Vec<f64> = cx.curve.iter().flat_map(|c| c.0.iter().map(|p| g(*p).rem_euclid(period))).collect();
    a.sort_by(f64::total_cmp);
    let Some(&last) = a.last() else { return 0.0 };
    let mut best = (a[0] + period - last, a[0]);
    for w in a.windows(2) {
        if w[1] - w[0] > best.0 {
            best = (w[1] - w[0], w[1]);
        }
    }
    best.1
}

/// Текст шага: посредник и сечения обеих поверхностей.
fn sect_text(cx: &Ctx, head: &str, sa: &Polylines, sb: &Polylines) -> String {
    format!("{head}.\n{} ∩ {{M}}: {};\n{} ∩ {{M}}: {}", cx.na, shape(sa), cx.nb, shape(sb))
}

/// Плоскости уровня ⊥ `n`; `mids` — свои промежуточные уровни; `keep` — какие шаги оставить.
fn planes(cx: &Ctx, n: V3, mids: Option<Vec<f64>>, keep: impl Fn(&Step) -> bool) -> Vec<Step> {
    let g = |p: V3| p.dot(n);
    let levels = plan(cx, &g, true, mids);
    let (kind, c) = if parallel(n, V3::Z) {
        ("горизонтальная", "z")
    } else if parallel(n, V3::Y) {
        ("фронтальная", "y")
    } else {
        ("профильная", "x")
    };
    let mut steps = make_steps(cx, &g, None, levels, &|v| Some(Med::Plane(Plane3 { n, d: v })));
    steps.retain(|s| keep(s));
    for s in &mut steps {
        let Med::Plane(pl) = s.med else { continue };
        s.what = sect_text(cx, &format!("{{M}} — {kind} плоскость уровня, {c} = {}", fmt(pl.d)), &s.sec_a, &s.sec_b);
    }
    steps
}

fn spheres(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, bd: &mut Build) -> Result<(), String> {
    let c = sphere_center(scene, geo, a, b)?;
    let g = |p: V3| (p - c).len();
    let levels = plan(cx, &g, false, None);
    let (main, note) = axes_field(axial(scene, geo, a), axial(scene, geo, b));
    let mut steps = make_steps(cx, &g, None, levels, &|r| Some(Med::Sphere(c, r)));
    for s in &mut steps {
        let Med::Sphere(_, r) = s.med else { continue };
        s.field = main;
        s.what = sect_text(cx, &format!("{{M}} — сфера с центром O, R = {}", fmt(r)), &s.sec_a, &s.sec_b);
    }
    bd.steps = steps;
    bd.center = Some(c);
    bd.note = note;
    Ok(())
}

fn eccentric(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, bd: &mut Build) -> Result<(), String> {
    let (t, o, axis) = eccentric_pair(scene, geo, a, b)?;
    let (c, ax, big, small) = torus(scene, geo, t).unwrap();
    let u = ax.any_perp().normalized();
    let v = ax.cross(u);
    let ang = |p: V3| ((p - c).dot(v)).atan2((p - c).dot(u));
    let tau = std::f64::consts::TAU;
    let off = unwrap_angle(cx, &ang, tau);
    let g = |p: V3| (ang(p) - off).rem_euclid(tau);
    let dir = |phi: f64| u * (phi + off).cos() + v * (phi + off).sin();
    // сфера через окружность тора в меридиональной плоскости φ с центром на оси
    let sphere = |phi: f64| -> Option<(V3, V3, f64)> {
        let d = dir(phi);
        let q = c + d * big;
        let m = ax.cross(d);
        match intersect_lines(Line3 { p: q, d: m }, axis, 1e-6 * (1.0 + q.len())) {
            // центр слишком далеко — сфера почти плоскость, на чертеже не поместится
            LineLineResult::Point(o) if (o - c).len() <= 3.0 * (big + small) => {
                Some((q, o, ((o - q).len().powi(2) + small * small).sqrt()))
            }
            _ => None,
        }
    };
    let levels = plan(cx, &g, false, None);
    let mut steps = make_steps(cx, &g, Some(tau), levels, &|phi| sphere(phi).map(|(_, o, r)| Med::Sphere(o, r)));
    let main = [V3::Y, V3::Z, V3::X].into_iter().find(|e| parallel(*e, ax));
    let (nt, no) = (name(scene, t), name(scene, o));
    for s in &mut steps {
        let Med::Sphere(oc, r) = s.med else { continue };
        let phi = s.level;
        let Some((q, _, _)) = sphere(phi) else { continue };
        let d = dir(phi);
        s.center = Some(oc);
        s.field = main;
        s.aux = vec![(c, c + d * (big + small * 1.3)), (q, oc)];
        s.what = sect_text(
            cx,
            &format!(
                "{{M}} — сфера через окружность тора {nt} в меридиональной плоскости (след проходит через центр тора); \
                 её центр — на перпендикуляре к этой плоскости из центра окружности, на оси {no}; R = {}",
                fmt(r)
            ),
            &s.sec_a,
            &s.sec_b,
        );
    }
    // ось второй поверхности по габариту построения
    let ts: Vec<f64> = steps.iter().filter_map(|s| s.center).map(|p| (p - axis.p).dot(axis.d)).collect();
    if let (Some(t0), Some(t1)) = (ts.iter().copied().reduce(f64::min), ts.iter().copied().reduce(f64::max)) {
        bd.aux.push((axis.p + axis.d * (t0 - 8.0), axis.p + axis.d * (t1 + 8.0)));
    }
    bd.steps = steps;
    bd.note = main.is_none().then(|| "ось тора не перпендикулярна плоскости проекций — сферы видны не окружностями".into());
    Ok(())
}

fn projecting_case(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, bd: &mut Build) -> Result<(), String> {
    let (p, q, d) = match (projecting(scene, geo, a), projecting(scene, geo, b)) {
        (Some(d), _) => (a, b, d),
        (_, Some(d)) => (b, a, d),
        _ => {
            return Err("ни одна из поверхностей не проецирующая (цилиндр или призма с образующими ⊥ плоскости проекций)".into());
        }
    };
    // плоскости уровня, дающие простое сечение второй поверхности
    let xq = axial(scene, geo, q);
    let n = [V3::Z, V3::Y, V3::X].into_iter().find(|e| simple_for(xq, *e)).unwrap_or(if parallel(d, V3::Z) { V3::Y } else { V3::Z });
    // точки — равномерно по длине вырожденной проекции линии (по очерку проецирующей)
    let flat = |x: V3| x - d * x.dot(d);
    let mut mids = Vec::new();
    let total: f64 = cx.curve.iter().map(|(l, c)| poly_len_flat(l, *c, &flat)).sum();
    if total > 0.0 {
        let stepl = total / (4 * (cx.meds + 1)) as f64;
        let mut acc = 0.0;
        let mut next = stepl * 0.5;
        for (line, closed) in cx.curve {
            let n_ = line.len();
            let cnt = if *closed { n_ } else { n_.saturating_sub(1) };
            for j in 0..cnt {
                let (x, y) = (line[j], line[(j + 1) % n_]);
                let l = (flat(y) - flat(x)).len();
                while next <= acc + l && l > 0.0 {
                    let pnt = x + (y - x) * ((next - acc) / l);
                    mids.push(pnt.dot(n));
                    next += stepl;
                }
                acc += l;
            }
        }
    }
    // симметричные точки дают одинаковые уровни: без повторов, равномерно meds штук
    mids.sort_by(f64::total_cmp);
    let span = mids.last().copied().unwrap_or(0.0) - mids.first().copied().unwrap_or(0.0);
    mids.dedup_by(|x, y| (*x - *y).abs() <= 0.02 * span);
    if mids.len() > cx.meds {
        let len = mids.len();
        mids = (0..cx.meds).map(|i| mids[((i as f64 + 0.5) * len as f64 / cx.meds as f64) as usize]).collect();
    }
    let mut steps = planes(cx, n, Some(mids), |_| true);
    let (np, nq) = (name(scene, p), name(scene, q));
    let fname = field_name(d);
    let kind = if parallel(d, V3::Z) {
        "горизонтально"
    } else if parallel(d, V3::Y) {
        "фронтально"
    } else {
        "профильно"
    };
    for s in &mut steps {
        let Med::Plane(pl) = s.med else { continue };
        let (sp, sq) = if p == a { (&s.sec_a, &s.sec_b) } else { (&s.sec_b, &s.sec_a) };
        s.what = format!(
            "на {fname} точки отмечены на очерке {np} (проекция линии совпадает с ним); через них — плоскость уровня {{M}} \
             ({} = {}).\n{nq} ∩ {{M}}: {} — по ней (по принадлежности {nq}) находят другие проекции точек;\n{np} ∩ {{M}}: {}",
            if parallel(n, V3::Z) {
                "z"
            } else if parallel(n, V3::Y) {
                "y"
            } else {
                "x"
            },
            fmt(pl.d),
            shape(sq),
            shape(sp)
        );
    }
    bd.steps = steps;
    bd.note = Some(format!(
        "{np} — {kind}-проецирующая поверхность: проекция линии пересечения на {fname} совпадает с её очерком, \
         остальные проекции точек находят по принадлежности {nq}"
    ));
    Ok(())
}

fn poly_len_flat(l: &[V3], closed: bool, flat: &dyn Fn(V3) -> V3) -> f64 {
    let n = l.len();
    let cnt = if closed { n } else { n.saturating_sub(1) };
    (0..cnt).map(|j| (flat(l[(j + 1) % n]) - flat(l[j])).len()).sum()
}

fn pencil(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, bd: &mut Build) -> Result<(), String> {
    let err = || "пучок плоскостей — для конических и цилиндрических поверхностей (конус, цилиндр, пирамида, призма)".to_string();
    let (ca, cb) = (conic(scene, geo, a).ok_or_else(err)?, conic(scene, geo, b).ok_or_else(err)?);
    let line = match (ca, cb) {
        (Conic::Apex(s1), Conic::Apex(s2)) => {
            if (s1 - s2).len() < 1e-6 * (1.0 + s1.len()) {
                return Err("у поверхностей общая вершина — линия пересечения распадается на общие образующие".into());
            }
            Some(Line3 { p: s1, d: (s2 - s1).normalized() })
        }
        (Conic::Apex(s), Conic::Dir(d)) | (Conic::Dir(d), Conic::Apex(s)) => Some(Line3 { p: s, d }),
        (Conic::Dir(_), Conic::Dir(_)) => None,
    };
    let mut steps;
    let base_n;
    match line {
        // плоскости через прямую SS₁: угол поворота вокруг неё
        Some(l) => {
            let u = l.d.any_perp().normalized();
            let v = l.d.cross(u);
            let ang = |p: V3| ((p - l.p).dot(v)).atan2((p - l.p).dot(u));
            let pi = std::f64::consts::PI;
            let off = unwrap_angle(cx, &ang, pi);
            let g = |p: V3| (ang(p) - off).rem_euclid(pi);
            let levels = plan(cx, &g, false, None);
            steps = make_steps(cx, &g, Some(pi), levels, &|th| {
                let w = u * (th + off).cos() + v * (th + off).sin();
                Plane3::from_point_normal(l.p, l.d.cross(w)).map(Med::Plane)
            });
            base_n = if l.d.z.abs() > 0.05 {
                V3::Z
            } else if l.d.y.abs() > 0.05 {
                V3::Y
            } else {
                V3::X
            };
            let what = match (ca, cb) {
                (Conic::Apex(_), Conic::Apex(_)) => "плоскость пучка через вершины",
                _ => "плоскость пучка через вершину параллельно образующим цилиндра",
            };
            for s in &mut steps {
                s.what = sect_text(cx, &format!("{{M}} — {what}; сечения — образующие"), &s.sec_a, &s.sec_b);
            }
            // прямая пучка: от вершин до следа на плоскости проекций и по габариту линии
            let base = Plane3 { n: base_n, d: 0.0 };
            let mut ts: Vec<f64> = cx.curve.iter().flat_map(|c| c.0.iter().map(|p| (*p - l.p).dot(l.d))).collect();
            for c in [ca, cb] {
                if let Conic::Apex(s) = c {
                    ts.push((s - l.p).dot(l.d));
                }
            }
            if let Some(m) = intersect_line_plane(l, base) {
                ts.push((m - l.p).dot(l.d));
                bd.marks.push((m, "M".into()));
            }
            let (t0, t1) = ts.iter().fold((f64::MAX, f64::MIN), |(x, y), t| (x.min(*t), y.max(*t)));
            bd.aux.push((l.p + l.d * (t0 - 5.0), l.p + l.d * (t1 + 5.0)));
        }
        // два цилиндра (призмы): плоскости, параллельные образующим обоих
        None => {
            let (Conic::Dir(d1), Conic::Dir(d2)) = (ca, cb) else { unreachable!() };
            let mut n = d1.cross(d2);
            if n.len() < 1e-6 {
                n = d1.cross(if parallel(d1, V3::Z) { V3::X } else { V3::Z });
            }
            let n = n.normalized();
            let g = |p: V3| p.dot(n);
            let levels = plan(cx, &g, true, None);
            steps = make_steps(cx, &g, None, levels, &|v| Some(Med::Plane(Plane3 { n, d: v })));
            for s in &mut steps {
                s.what =
                    sect_text(cx, "{M} — плоскость, параллельная образующим обеих поверхностей; сечения — образующие", &s.sec_a, &s.sec_b);
            }
            base_n = if parallel(n, V3::Z) { V3::Y } else { V3::Z };
        }
    }
    // след каждой плоскости на плоскости проекций (z = 0 или y = 0)
    let base = Plane3 { n: base_n, d: 0.0 };
    let mark = bd.marks.first().map(|m| m.0);
    for s in &mut steps {
        let Med::Plane(pl) = s.med else { continue };
        let Some(tr) = intersect_planes(pl, base) else { continue };
        let d = tr.d.normalized();
        let pts: Vec<V3> = s
            .sec_a
            .iter()
            .chain(&s.sec_b)
            .flat_map(|x| x.0.iter().copied())
            .filter(|p| p.dot(base_n).abs() < 1e-6 * (1.0 + p.len()) + 1e-3)
            .chain(mark)
            .collect();
        let ts: Vec<f64> = pts.iter().map(|p| (*p - tr.p).dot(d)).collect();
        if let (Some(t0), Some(t1)) = (ts.iter().copied().reduce(f64::min), ts.iter().copied().reduce(f64::max)) {
            s.aux.push((tr.p + d * (t0 - 6.0), tr.p + d * (t1 + 6.0)));
        }
    }
    bd.steps = steps;
    Ok(())
}

/// Имя вершины многогранника — по совпадающей точке сцены.
fn vertex_name(scene: &Scene, geo: &HashMap<Id, Geo>, p: V3) -> Option<String> {
    scene
        .objects
        .iter()
        .find(|o| matches!(geo.get(&o.id), Some(Geo::Point(q)) if (*q - p).len() < 1e-9 * (1.0 + p.len())))
        .map(|o| o.name.clone())
}

fn edges(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, bd: &mut Build) -> Result<(), String> {
    let mut steps = Vec::new();
    let mut k = 0;
    for (pid, oid) in [(a, b), (b, a)] {
        let Some(Geo::Poly(pg)) = geo.get(&pid) else { continue };
        let other = if oid == a { &cx.ta } else { &cx.tb };
        let (pn, on) = (name(scene, pid), name(scene, oid));
        for (p, q) in pg.edges() {
            k += 1;
            let d = q - p;
            let mut ts = line_hits(other, p, d);
            ts.retain(|t| (-1e-9..=1.0 + 1e-9).contains(t));
            if ts.is_empty() {
                continue;
            }
            let (n, kind) = if parallel(d, V3::Z) {
                (d.cross(V3::Y), "фронтально-проецирующая")
            } else {
                (d.cross(V3::Z), "горизонтально-проецирующая")
            };
            let Some(pl) = Plane3::from_point_normal(p, n) else { continue };
            let sec_o = slice(other, pl);
            let edge = vec![(vec![p, q], false)];
            let en = match (vertex_name(scene, geo, p), vertex_name(scene, geo, q)) {
                (Some(x), Some(y)) => format!("{x}{y}"),
                _ => format!("№{k}"),
            };
            let what = format!(
                "ребро {en} тела {pn}: через него — {kind} плоскость {{M}} (её след совпадает с проекцией ребра).\n\
                 {on} ∩ {{M}}: {};\nребро пересекает это сечение",
                shape(&sec_o)
            );
            let pts: Vec<V3> = ts.iter().map(|t| p + d * *t).collect();
            let (sa, sb) = if pid == a { (edge, sec_o) } else { (sec_o, edge) };
            let mut s = Step::new(Med::Plane(pl), sa, sb, pts, true);
            s.what = what;
            steps.push(s);
        }
    }
    if steps.is_empty() {
        return Err("рёбра не пересекают другое тело — способ рёбер неприменим".into());
    }
    // с кривой поверхностью линия на гранях — кривая: промежуточные точки плоскостями уровня
    let curved = [a, b].iter().any(|i| matches!(geo.get(i), Some(Geo::Surface(_))));
    if curved {
        steps.extend(planes(cx, V3::Z, None, |s| !s.key));
        bd.note = Some("между точками на рёбрах линия на гранях кривая — промежуточные точки найдены горизонтальными плоскостями".into());
    } else {
        bd.note = Some("точки на рёбрах соединяют отрезками в пределах граней, общих для обоих тел".into());
    }
    bd.steps = steps;
    Ok(())
}

// ---------------------------------------------------------------- очерки

/// Нормали поверхности, интерполированные по треугольникам сетки.
struct NormalField {
    tris: Vec<([V3; 3], [V3; 3], V3)>,
}

impl NormalField {
    fn new(sg: &SurfGeo) -> NormalField {
        let nr = sg.normals();
        let nv = sg.nv();
        let mut tris = Vec::new();
        for (i0, i1) in sg.cells_u() {
            for j in 0..nv.saturating_sub(1) {
                let c = [(i0, j), (i1, j), (i1, j + 1), (i0, j + 1)];
                for t in [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] {
                    let p = t.map(|(i, j)| sg.grid[i][j]);
                    let n = t.map(|(i, j)| nr[i][j]);
                    tris.push((p, n, (p[0] + p[1] + p[2]) / 3.0));
                }
            }
        }
        NormalField { tris }
    }
    fn normal(&self, p: V3) -> V3 {
        let Some((t, n, _)) = self.tris.iter().min_by(|a, b| (a.2 - p).len().total_cmp(&(b.2 - p).len())) else {
            return V3::ZERO;
        };
        let (v0, v1, v2) = (t[1] - t[0], t[2] - t[0], p - t[0]);
        let (d00, d01, d11, d20, d21) = (v0.dot(v0), v0.dot(v1), v1.dot(v1), v2.dot(v0), v2.dot(v1));
        let den = d00 * d11 - d01 * d01;
        if den.abs() < 1e-18 {
            return n[0];
        }
        let w1 = ((d11 * d20 - d01 * d21) / den).max(0.0);
        let w2 = ((d00 * d21 - d01 * d20) / den).max(0.0);
        let w0 = (1.0 - w1 - w2).max(0.0);
        let s = w0 + w1 + w2;
        (n[0] * w0 + n[1] * w1 + n[2] * w2) / s.max(1e-12)
    }
}

/// Шаги «очерк на π₁/π₂»: точки линии на очерковых линиях поверхностей —
/// там нормаль поверхности ⊥ направлению проецирования и меняется видимость.
fn outline_steps(geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx, have: &[V3]) -> Vec<Step> {
    let mut out = Vec::new();
    for e in [V3::Z, V3::Y] {
        let fname = field_name(e);
        let mut pts: Vec<V3> = Vec::new();
        let mut secs: [Polylines; 2] = [Vec::new(), Vec::new()];
        let mut whose: Vec<&str> = Vec::new();
        for (i, (id, nm)) in [(a, &cx.na), (b, &cx.nb)].into_iter().enumerate() {
            let Some(Geo::Surface(sg)) = geo.get(&id) else { continue };
            let nf = NormalField::new(sg);
            let mut found = false;
            for (line, closed) in cx.curve {
                let s: Vec<f64> = line.iter().map(|p| nf.normal(*p).dot(e)).collect();
                // поверхность проецирующая в этом поле — очерк вырожден
                if s.iter().filter(|x| x.abs() < 0.02).count() * 10 > s.len() * 3 {
                    continue;
                }
                let n = line.len();
                let cnt = if *closed { n } else { n.saturating_sub(1) };
                for j in 0..cnt {
                    let (sp, sq) = (s[j], s[(j + 1) % n]);
                    if (sp < 0.0) != (sq < 0.0) {
                        let (p, q) = (line[j], line[(j + 1) % n]);
                        let x = p + (q - p) * (sp / (sp - sq));
                        if !have.iter().chain(&pts).any(|h| (*h - x).len() <= 2.0 * cx.ptol) {
                            pts.push(x);
                            found = true;
                        }
                    }
                }
            }
            if found {
                let normals = sg.normals();
                secs[i] = crate::sections::chain(&sg.silhouette(e, &normals), cx.ptol);
                whose.push(nm);
            }
        }
        if pts.is_empty() {
            continue;
        }
        let [sa, sb] = secs;
        let mut s = Step::new(Med::Outline(e), sa, sb, pts, true);
        s.field = Some(e);
        s.what = format!(
            "очерк на {fname}: линия пересечения касается очерковых линий {} — в этих точках меняется её видимость на {fname}",
            whose.join(", ")
        );
        out.push(s);
    }
    out
}

// ---------------------------------------------------------------- теорема Монжа

/// Расстояние от точки до треугольника.
fn dist_tri(p: V3, t: &Tri) -> f64 {
    let (a, b, c) = (t[0], t[1], t[2]);
    let n = (b - a).cross(c - a);
    if n.len() < 1e-12 {
        return (p - a).len();
    }
    let n = n.normalized();
    let q = p - n * (p - a).dot(n);
    let inside = [(a, b), (b, c), (c, a)].iter().all(|(x, y)| (*y - *x).cross(q - *x).dot(n) >= 0.0);
    if inside {
        return (p - q).len();
    }
    let seg = |x: V3, y: V3| {
        let d = y - x;
        let t = ((p - x).dot(d) / d.dot(d).max(1e-18)).clamp(0.0, 1.0);
        (p - (x + d * t)).len()
    };
    seg(a, b).min(seg(b, c)).min(seg(c, a))
}

fn seg_cross2(p1: (f64, f64), p2: (f64, f64), q1: (f64, f64), q2: (f64, f64)) -> Option<f64> {
    let r = (p2.0 - p1.0, p2.1 - p1.1);
    let s = (q2.0 - q1.0, q2.1 - q1.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let w = (q1.0 - p1.0, q1.1 - p1.1);
    let t = (w.0 * s.1 - w.1 * s.0) / den;
    let u = (w.0 * r.1 - w.1 * r.0) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// Две поверхности вращения, описанные около общей сферы: линия пересечения —
/// две плоские кривые (теорема Монжа).
fn monge(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id, cx: &Ctx) -> Option<Monge> {
    let c = sphere_center(scene, geo, a, b).ok()?;
    let (xa, xb) = (axial(scene, geo, a), axial(scene, geo, b));
    if matches!(xa, Some(Axial::Center(_))) || matches!(xb, Some(Axial::Center(_))) {
        return None;
    }
    let field = axes_field(xa, xb).0?;
    let rin = |t: &[Tri]| t.iter().map(|x| dist_tri(c, x)).fold(f64::MAX, f64::min);
    let (ra, rb) = (rin(&cx.ta), rin(&cx.tb));
    if (ra - rb).abs() > 0.02 * ra.max(rb) {
        return None;
    }
    // в плоскости осей: точки пересечения очерковых образующих
    let (u, v) = if parallel(field, V3::Y) {
        (V3::X, V3::Z)
    } else if parallel(field, V3::Z) {
        (V3::X, V3::Y)
    } else {
        (V3::Y, V3::Z)
    };
    let pl = Plane3 { n: field, d: field.dot(c) };
    let (sa, sb) = (slice(&cx.ta, pl), slice(&cx.tb, pl));
    let f2 = |p: V3| (p.dot(u), p.dot(v));
    let mut xs: Vec<V3> = Vec::new();
    for (la, ca) in &sa {
        for (lb, cb) in &sb {
            let (na, nb) = (la.len(), lb.len());
            for i in 0..if *ca { na } else { na.saturating_sub(1) } {
                for j in 0..if *cb { nb } else { nb.saturating_sub(1) } {
                    let (p1, p2) = (la[i], la[(i + 1) % na]);
                    if let Some(t) = seg_cross2(f2(p1), f2(p2), f2(lb[j]), f2(lb[(j + 1) % nb])) {
                        push_unique(&mut xs, p1 + (p2 - p1) * t, 5.0 * cx.ptol);
                    }
                }
            }
        }
    }
    if xs.len() != 4 {
        return None;
    }
    let pairs = [[(0, 1), (2, 3)], [(0, 2), (1, 3)], [(0, 3), (1, 2)]];
    let segs = pairs.iter().find_map(|pp| {
        let (s1, s2) = ((xs[pp[0].0], xs[pp[0].1]), (xs[pp[1].0], xs[pp[1].1]));
        seg_cross2(f2(s1.0), f2(s1.1), f2(s2.0), f2(s2.1)).map(|_| vec![s1, s2])
    })?;
    // все точки линии — на этих двух прямых (в поле плоскости осей)
    let size: f64 = (xs[0] - xs[1]).len().max((xs[2] - xs[3]).len()).max(1e-9);
    let dist = |p: V3, (x, y): (V3, V3)| {
        let (p, x, y) = (f2(p), f2(x), f2(y));
        let d = (y.0 - x.0, y.1 - x.1);
        ((p.0 - x.0) * d.1 - (p.1 - x.1) * d.0).abs() / (d.0.hypot(d.1)).max(1e-12)
    };
    let ok = cx.curve.iter().flat_map(|l| &l.0).all(|p| segs.iter().any(|s| dist(*p, *s) < 0.03 * size));
    ok.then_some(Monge { c, r: (ra + rb) / 2.0, field, segs })
}

// ---------------------------------------------------------------- описания

fn plural(n: usize, one: &str, few: &str, many: &str) -> String {
    let w = match (n % 10, n % 100) {
        (1, x) if x != 11 => one,
        (2..=4, x) if !(12..=14).contains(&x) => few,
        _ => many,
    };
    if n == 1 { w.to_string() } else { format!("{n} {w}") }
}

/// Вид линии сечения: окружность, прямые (образующие) или кривая.
pub fn shape(parts: &Polylines) -> String {
    if parts.is_empty() {
        return "не пересекает".into();
    }
    let n = parts.len();
    let radii: Vec<f64> = parts.iter().filter_map(|(p, closed)| if *closed { circle_of(p, 0.01).map(|c| c.2) } else { None }).collect();
    if radii.len() == n {
        let rs = radii.iter().map(|r| fmt(*r)).collect::<Vec<_>>().join(", ");
        return format!("{} R = {rs}", plural(n, "окружность", "окружности", "окружностей"));
    }
    let line = |p: &[V3]| {
        let (Some(a), Some(b)) = (p.first(), p.last()) else { return false };
        let d = *b - *a;
        let l = d.len();
        l > 1e-9 && p.iter().all(|q| (*q - *a).cross(d).len() / l <= 0.01 * l)
    };
    // ломаная из одной или двух прямых (две образующие через вершину конуса)
    let lines: Option<usize> = parts.iter().try_fold(0, |acc, (p, closed)| {
        if *closed {
            None
        } else if line(p) {
            Some(acc + 1)
        } else {
            (1..p.len().saturating_sub(1)).any(|k| line(&p[..=k]) && line(&p[k..])).then_some(acc + 2)
        }
    });
    let polygon = parts.iter().all(|(p, closed)| *closed && p.len() <= 12);
    if let Some(n) = lines {
        plural(n, "прямая", "прямые", "прямых")
    } else if polygon {
        plural(n, "многоугольник", "многоугольника", "многоугольников")
    } else {
        plural(n, "кривая", "кривые", "кривых")
    }
}

/// Пояснение к шагу `k` построения.
pub fn describe_step(b: &Build, k: usize) -> String {
    let Some(s) = b.steps.get(k) else { return String::new() };
    let first = b.first_point(k);
    let nums: Vec<String> = (first..first + s.pts.len()).map(|i| i.to_string()).collect();
    let pts = match (s.pts.len(), s.key, s.med) {
        (0, _, _) => "общих точек нет".to_string(),
        (1, _, Med::Outline(_)) => format!("точка на очерке {}", nums[0]),
        (_, _, Med::Outline(_)) => format!("точки на очерке {}", nums.join(", ")),
        (1, true, _) => format!("опорная точка {}", nums[0]),
        (_, true, _) => format!("опорные точки {}", nums.join(", ")),
        (1, false, _) => format!("точка {}", nums[0]),
        (_, false, _) => format!("точки {}", nums.join(", ")),
    };
    let sep = if matches!(s.med, Med::Outline(_)) { ": " } else { ";\nобщие точки линий — " };
    format!("{}{sep}{pts}.", s.what)
}

/// Пояснение к случаю теоремы Монжа.
pub fn describe_monge(m: &Monge) -> String {
    format!(
        "Теорема Монжа: обе поверхности описаны около общей сферы (R ≈ {}, центр O) — линия пересечения \
         распадается на две плоские кривые; на {} они проецируются отрезками, соединяющими точки \
         пересечения очерков.",
        fmt(m.r),
        field_name(m.field)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Scene, default_meds};

    fn cone_cyl() -> (Scene, Id) {
        let mut s = Scene::default();
        let n = s.add("N".into(), Def::Point { p: V3::new(100.0, 45.0, 0.0) });
        let k = s.add("k".into(), Def::Circle { c: n, axis: Axis::Z, r: 30.0 });
        let sp = s.add("S".into(), Def::Point { p: V3::new(100.0, 45.0, 70.0) });
        let cone = s.add("Λ".into(), Def::SurfCone { dir: k, apex: sp });
        let q = s.add("Q".into(), Def::Point { p: V3::new(60.0, 45.0, 25.0) });
        let k2 = s.add("m".into(), Def::Circle { c: q, axis: Axis::X, r: 12.0 });
        let g1 = s.add("G".into(), Def::Point { p: V3::new(60.0, 45.0, 25.0) });
        let g2 = s.add("H".into(), Def::Point { p: V3::new(140.0, 45.0, 25.0) });
        let g = s.add("g".into(), Def::Segment { a: g1, b: g2 });
        let cyl = s.add("Φ".into(), Def::SurfCyl { dir: k2, genr: g, bound: None });
        let l = s.add("l".into(), Def::SurfInter { a: cone, b: cyl, method: InterMethod::Spheres, meds: default_meds(), step: 0 });
        (s, l)
    }

    fn set_method(s: &mut Scene, l: Id, m: InterMethod) {
        if let Some(Def::SurfInter { method, .. }) = s.get_mut(l).map(|o| &mut o.def) {
            *method = m;
        }
    }

    #[test]
    fn axes_and_center() {
        let (s, l) = cone_cyl();
        let g = s.evaluate();
        let Def::SurfInter { a, b, .. } = s.get(l).unwrap().def else { panic!() };
        let c = sphere_center(&s, &g, a, b).unwrap();
        assert!((c - V3::new(100.0, 45.0, 25.0)).len() < 1e-6, "{c:?}");
        // цилиндр с образующими ∥ X — профильно-проецирующий: частный случай
        assert_eq!(suggest(&s, &g, a, b), InterMethod::Projecting);
    }

    #[test]
    fn spheres_cut_circles_and_points_lie_on_both() {
        let (s, l) = cone_cyl();
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        assert_eq!(b.method, InterMethod::Spheres);
        assert!(b.steps.len() >= default_meds() + 2, "{}", b.steps.len());
        let c = b.center.unwrap();
        for st in &b.steps {
            let Med::Sphere(_, r) = st.med else { continue };
            for p in &st.pts {
                assert!(((*p - c).len() - r).abs() < 1e-3 * r, "точка не на сфере");
            }
            if !st.key {
                assert!(shape(&st.sec_a).contains("окружн"), "{}", shape(&st.sec_a));
                assert!(shape(&st.sec_b).contains("окружн"), "{}", shape(&st.sec_b));
                assert!(!st.pts.is_empty());
            }
        }
        let text = describe_step(b, 0);
        assert!(text.contains("Σ₁") && text.contains("опорн"), "{text}");
        // сферы видны в поле π₂ (плоскость осей фронтальная)
        assert!(b.steps.iter().filter(|s| matches!(s.med, Med::Sphere(..))).all(|s| s.field == Some(V3::Y)));
    }

    #[test]
    fn outline_points_on_frontal_contour() {
        let (mut s, l) = cone_cyl();
        set_method(&mut s, l, InterMethod::Projecting);
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        // на π₂ очерк цилиндра — образующие z = 13 и z = 37 — совпадает с крайними
        // точками; на π₁ очерк цилиндра — образующие y = 33 и y = 57
        let outl: Vec<&Step> = b.steps.iter().filter(|s| matches!(s.med, Med::Outline(_))).collect();
        let h = outl.iter().find(|s| matches!(s.med, Med::Outline(e) if e == V3::Z)).expect("очерк на π₁");
        assert!(!h.pts.is_empty());
        for p in &h.pts {
            assert!((p.y - 33.0).abs() < 0.6 || (p.y - 57.0).abs() < 0.6, "{p:?}");
        }
        assert!(describe_step(b, b.steps.iter().position(|s| std::ptr::eq(s, *h)).unwrap()).contains("очерк"));
    }

    #[test]
    fn level_planes() {
        let (mut s, l) = cone_cyl();
        set_method(&mut s, l, InterMethod::Planes(Axis::Z));
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        let Med::Plane(top) = b.steps[0].med else { panic!() };
        assert!((top.d - 37.0).abs() < 0.5, "{}", top.d);
        let mid = b.steps.iter().find(|s| !s.key).unwrap();
        assert!(shape(&mid.sec_a).starts_with("окружность"), "{}", shape(&mid.sec_a));
        assert!(shape(&mid.sec_b).contains("прям"), "{}", shape(&mid.sec_b));
        assert!(describe_step(b, 0).contains("Γ₁ — горизонтальная"), "{}", describe_step(b, 0));
    }

    #[test]
    fn projecting_case_uses_cone_parallels() {
        let (mut s, l) = cone_cyl();
        set_method(&mut s, l, InterMethod::Auto);
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        assert_eq!(b.method, InterMethod::Projecting);
        // плоскости — горизонтальные (параллели конуса), не профильные
        for st in &b.steps {
            if let Med::Plane(pl) = st.med {
                assert!(parallel(pl.n, V3::Z));
            }
        }
        assert!(b.note.as_ref().unwrap().contains("профильно-проецирующая"));
        assert!(b.steps.iter().filter(|s| !s.key).count() >= 3);
    }

    #[test]
    fn skew_axes_rejected() {
        let (mut s, l) = cone_cyl();
        for o in &mut s.objects {
            if let Def::Point { p } = &mut o.def
                && (p.z - 25.0).abs() < 1e-9
            {
                p.y = 50.0;
            }
        }
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        assert!(matches!(r.as_ref(), Err(e) if e.contains("скрещиваются")), "{:?}", r.as_ref().as_ref().err());
    }

    #[test]
    fn old_files_load() {
        let d: Def = serde_json::from_str(r#"{"SurfInter":{"a":1,"b":2}}"#).unwrap();
        assert_eq!(d, Def::SurfInter { a: 1, b: 2, method: InterMethod::None, meds: default_meds(), step: 0 });
    }

    /// Все примеры со способами посредников строятся, у каждого способа есть точки.
    #[test]
    fn demos_build() {
        let mut methods = Vec::new();
        for s in [Scene::demo_mediators(), Scene::demo_mediators2(), Scene::demo_mediators3()] {
            let g = s.evaluate();
            for o in &s.objects {
                let Some(r) = for_object(&s, &g, o.id) else { continue };
                let b = r.as_ref().as_ref().unwrap_or_else(|e| panic!("{}: {e}", o.name));
                assert!(b.steps.iter().any(|s| !s.pts.is_empty()), "{}", o.name);
                for st in &b.steps {
                    assert!(!st.what.contains("{M}"), "{}", st.what);
                }
                methods.push((o.name.clone(), b.method, b.monge.is_some()));
            }
        }
        let has = |m: InterMethod| methods.iter().any(|x| x.1 == m);
        for m in [
            InterMethod::Planes(Axis::Z),
            InterMethod::Spheres,
            InterMethod::Projecting,
            InterMethod::Pencil,
            InterMethod::Eccentric,
            InterMethod::Edges,
        ] {
            assert!(has(m), "нет способа {m:?}: {methods:?}");
        }
        assert!(methods.iter().any(|x| x.2), "не распознан случай Монжа: {methods:?}");
    }

    #[test]
    fn suggest_picks_by_surfaces() {
        let s = Scene::demo_mediators3();
        let g = s.evaluate();
        for o in &s.objects {
            let Def::SurfInter { a, b, method, .. } = o.def else { continue };
            assert_eq!(suggest(&s, &g, a, b), method, "{}", o.name);
        }
    }

    #[test]
    fn pencil_sections_are_generators() {
        let s = Scene::demo_mediators3();
        let g = s.evaluate();
        let o = s.objects.iter().find(|o| matches!(o.def, Def::SurfInter { method: InterMethod::Pencil, .. })).unwrap();
        let r = for_object(&s, &g, o.id).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        let mid = b.steps.iter().find(|s| !s.key && !s.pts.is_empty()).unwrap();
        assert!(shape(&mid.sec_a).contains("прям"), "{}", shape(&mid.sec_a));
        assert!(shape(&mid.sec_b).contains("прям"), "{}", shape(&mid.sec_b));
        assert!(b.marks.iter().any(|m| m.1 == "M"));
        assert!(b.steps.iter().filter(|s| !s.aux.is_empty()).count() > 2);
    }

    #[test]
    fn eccentric_points_on_their_spheres() {
        let s = Scene::demo_mediators3();
        let g = s.evaluate();
        let o = s.objects.iter().find(|o| matches!(o.def, Def::SurfInter { method: InterMethod::Eccentric, .. })).unwrap();
        let r = for_object(&s, &g, o.id).unwrap();
        let b = r.as_ref().as_ref().unwrap();
        let mut centers = Vec::new();
        for st in &b.steps {
            let Med::Sphere(c, r) = st.med else { continue };
            assert_eq!(st.center, Some(c));
            push_unique(&mut centers, c, 1e-6);
            for p in &st.pts {
                assert!(((*p - c).len() - r).abs() < 0.025 * r, "{} != {r}", (*p - c).len());
            }
        }
        assert!(centers.len() > 3, "центры сфер должны быть разными");
    }
}
