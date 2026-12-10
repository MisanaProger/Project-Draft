//! Способы посредников для построения линии пересечения двух поверхностей:
//! вспомогательные секущие плоскости уровня и концентрические сферы.
//!
//! Посредник рассекает обе поверхности по простым линиям (окружностям, прямым);
//! точки пересечения этих линий — точки искомой линии. Сечения считаются по
//! сеткам поверхностей, а сами точки берутся на уже найденной линии пересечения,
//! поэтому лежат на ней точно.

use crate::geom::{intersect_lines, Line3, LineLineResult, Plane3, V3};
use crate::scene::{axis_vec, fmt, Axis, Def, Geo, Id, InterMethod, Scene};
use crate::sections::{slice_by, solid_tris, Polylines, Tri};
use std::collections::HashMap;

/// Посредник: плоскость или сфера.
#[derive(Clone, Copy, Debug)]
pub enum Med {
    Plane(Plane3),
    Sphere(V3, f64),
}

impl Med {
    /// Неявная функция посредника: 0 на нём, знак — сторона.
    pub fn f(&self, p: V3) -> f64 {
        match *self {
            Med::Plane(pl) => pl.signed_dist(p),
            Med::Sphere(c, r) => (p - c).len() - r,
        }
    }
}

/// Шаг построения: посредник, его сечения обеих поверхностей и общие точки.
pub struct Step {
    pub med: Med,
    pub sec_a: Polylines,
    pub sec_b: Polylines,
    pub pts: Vec<V3>,
    /// Опорный посредник: проходит через крайнюю точку линии пересечения
    /// (высшую/низшую, ближайшую к центру сфер…).
    pub key: bool,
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
    /// Нормаль плоскости проекций, на которой сферы-посредники рассекают
    /// поверхности по отрезкам (плоскость осей ей параллельна); сферы и их сечения
    /// показываются только в этом поле эпюра.
    pub main: Option<V3>,
}

impl Build {
    /// Имя посредника шага `k` (с нуля): Γ₁, Γ₂… — плоскости, Σ₁, Σ₂… — сферы.
    pub fn med_name(&self, k: usize) -> String {
        let letter = if self.method == InterMethod::Spheres { "Σ" } else { "Γ" };
        format!("{letter}{}", sub_num(k + 1))
    }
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
    }
}

pub const METHODS: [InterMethod; 6] = [
    InterMethod::None,
    InterMethod::Auto,
    InterMethod::Planes(Axis::Z),
    InterMethod::Planes(Axis::Y),
    InterMethod::Planes(Axis::X),
    InterMethod::Spheres,
];

/// Ось поверхности вращения или центр сферы.
#[derive(Clone, Copy, Debug)]
pub enum Axial {
    Center(V3),
    /// Ось; `cyl` — цилиндр (образующие параллельны оси).
    Axis { line: Line3, cyl: bool },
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

/// Ось или центр поверхности `id`, если это поверхность вращения
/// (сфера, тор, прямой круговой цилиндр и конус, эллипсоид вращения…).
pub fn axial(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<Axial> {
    let pt = |i: Id| geo.get(&i).and_then(|g| g.as_point());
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

fn name(scene: &Scene, id: Id) -> String {
    scene.get(id).map(|o| o.name.clone()).unwrap_or_else(|| "?".into())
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
            LineLineResult::Parallel => Err(
                "оси поверхностей параллельны — концентрические сферы неприменимы (подойдут плоскости, ⊥ осям)".into(),
            ),
            LineLineResult::Skew(_) => Err("оси поверхностей скрещиваются — концентрические сферы неприменимы".into()),
        },
    }
}

/// Подходящий способ: плоскости уровня, рассекающие обе поверхности по
/// окружностям или прямым, иначе — концентрические сферы, иначе — горизонтальные плоскости.
pub fn suggest(scene: &Scene, geo: &HashMap<Id, Geo>, a: Id, b: Id) -> InterMethod {
    let (xa, xb) = (axial(scene, geo, a), axial(scene, geo, b));
    let simple = |x: Option<Axial>, n: V3| match x {
        Some(Axial::Center(_)) => true,
        // ⊥ оси — окружности; цилиндр плоскостью ∥ оси — по образующим
        Some(Axial::Axis { line, cyl }) => parallel(line.d, n) || (cyl && line.d.dot(n).abs() < 1e-6),
        None => false,
    };
    for ax in [Axis::Z, Axis::Y, Axis::X] {
        if simple(xa, axis_vec(ax)) && simple(xb, axis_vec(ax)) {
            return InterMethod::Planes(ax);
        }
    }
    if sphere_center(scene, geo, a, b).is_ok() {
        InterMethod::Spheres
    } else {
        InterMethod::Planes(Axis::Z)
    }
}

/// Построение для линии пересечения `id`, если у неё выбран способ.
pub fn for_object(scene: &Scene, geo: &HashMap<Id, Geo>, id: Id) -> Option<Result<Build, String>> {
    let Def::SurfInter { a, b, method, meds, .. } = scene.get(id)?.def else { return None };
    if method == InterMethod::None {
        return None;
    }
    Some(build(scene, geo, id, a, b, method, meds))
}

/// Построение линии пересечения `id` поверхностей `a` и `b` способом `method`
/// с `meds` промежуточными посредниками (опорные добавляются сверх них).
pub fn build(
    scene: &Scene,
    geo: &HashMap<Id, Geo>,
    id: Id,
    a: Id,
    b: Id,
    method: InterMethod,
    meds: usize,
) -> Result<Build, String> {
    let Some(Geo::Curves(curve)) = geo.get(&id) else {
        return Err("линия пересечения не построена".into());
    };
    let tris = |i: Id| geo.get(&i).and_then(solid_tris).ok_or_else(|| format!("{} не определена", name(scene, i)));
    let (ta, tb) = (tris(a)?, tris(b)?);
    let method = if method == InterMethod::Auto { suggest(scene, geo, a, b) } else { method };
    match method {
        InterMethod::Planes(ax) => {
            let n = axis_vec(ax);
            let steps = steps(&ta, &tb, curve, |p| p.dot(n), |v| Med::Plane(Plane3 { n, d: v }), meds, true);
            Ok(Build { method, steps, center: None, note: None, main: None })
        }
        InterMethod::Spheres => {
            let c = sphere_center(scene, geo, a, b)?;
            let steps = steps(&ta, &tb, curve, |p| (p - c).len(), |r| Med::Sphere(c, r), meds, false);
            // плоскость осей ∥ плоскости проекций — тогда сечения видны отрезками
            let fields = [V3::Y, V3::Z, V3::X];
            let (main, note) = match (axial(scene, geo, a), axial(scene, geo, b)) {
                (Some(Axial::Axis { line: l1, .. }), Some(Axial::Axis { line: l2, .. })) => {
                    let n = l1.d.cross(l2.d);
                    match fields.iter().find(|e| parallel(n, **e)) {
                        Some(e) => (Some(*e), None),
                        None => (
                            None,
                            Some(
                                "плоскость осей не параллельна плоскостям проекций: сечения сферами \
                                 проецируются эллипсами — удобнее сначала заменить плоскости проекций"
                                    .to_string(),
                            ),
                        ),
                    }
                }
                // сфера и поверхность вращения: поле, параллельное оси
                (Some(Axial::Axis { line, .. }), _) | (_, Some(Axial::Axis { line, .. })) => {
                    (fields.iter().find(|e| e.dot(line.d).abs() < 1e-6).copied(), None)
                }
                _ => (None, None),
            };
            Ok(Build { method, steps, center: Some(c), note, main })
        }
        InterMethod::None | InterMethod::Auto => Err("способ не выбран".into()),
    }
}

fn push_unique(v: &mut Vec<V3>, p: V3, tol: f64) {
    if !v.iter().any(|q| (*q - p).len() <= tol) {
        v.push(p);
    }
}

/// Шаги построения по уровням функции `g` (координата вдоль нормали плоскостей
/// или расстояние до центра сфер). `desc` — от больших значений к меньшим.
fn steps(
    ta: &[Tri],
    tb: &[Tri],
    curve: &Polylines,
    g: impl Fn(V3) -> f64,
    mk: impl Fn(f64) -> Med,
    meds: usize,
    desc: bool,
) -> Vec<Step> {
    let all: Vec<V3> = curve.iter().flat_map(|c| c.0.iter().copied()).collect();
    let Some(first) = all.first() else { return Vec::new() };
    let (lo, hi) = all.iter().fold((g(*first), g(*first)), |(l, h), p| (l.min(g(*p)), h.max(g(*p))));
    let span = hi - lo;
    let (bmin, bmax) = all.iter().fold((*first, *first), |(l, h), p| (l.min(*p), h.max(*p)));
    let ptol = 1e-6 * (1.0 + (bmax - bmin).len());
    let vtol = 1e-3 * span.max(ptol);

    // опорные уровни — крайние точки каждой части линии
    let mut levels: Vec<(f64, bool, Vec<V3>)> = Vec::new();
    for (pts, _) in curve {
        let Some(p0) = pts.first() else { continue };
        let (pmin, pmax) = pts.iter().fold((*p0, *p0), |(l, h), p| {
            (if g(*p) < g(l) { *p } else { l }, if g(*p) > g(h) { *p } else { h })
        });
        for p in [pmin, pmax] {
            let v = g(p);
            match levels.iter_mut().find(|l| (l.0 - v).abs() <= vtol) {
                Some(l) => push_unique(&mut l.2, p, ptol),
                None => levels.push((v, true, vec![p])),
            }
        }
    }
    let sort = |l: &mut Vec<(f64, bool, Vec<V3>)>| {
        l.sort_by(|a, b| if desc { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
    };
    sort(&mut levels);
    // промежуточные — равномерно между крайними значениями
    if span > ptol {
        let mut mid: Vec<(f64, bool, Vec<V3>)> = (1..=meds)
            .map(|i| lo + span * i as f64 / (meds + 1) as f64)
            .filter(|v| !levels.iter().any(|l| (l.0 - v).abs() <= 10.0 * vtol))
            .map(|v| (v, false, Vec::new()))
            .collect();
        sort(&mut mid);
        levels.extend(mid);
    }

    levels
        .into_iter()
        .map(|(v, key, extreme)| {
            let med = mk(v);
            let mut pts = extreme;
            for (line, closed) in curve {
                let n = line.len();
                let cnt = if *closed { n } else { n.saturating_sub(1) };
                for j in 0..cnt {
                    let (p, q) = (line[j], line[(j + 1) % n]);
                    let (fp, fq) = (g(p) - v, g(q) - v);
                    if (fp < 0.0) != (fq < 0.0) {
                        push_unique(&mut pts, p + (q - p) * (fp / (fp - fq)), ptol.max(1e-4 * span));
                    }
                }
            }
            Step {
                med,
                sec_a: slice_by(ta, |p| med.f(p)),
                sec_b: slice_by(tb, |p| med.f(p)),
                pts,
                key,
            }
        })
        .collect()
}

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
    let radii: Vec<f64> = parts
        .iter()
        .filter_map(|(p, closed)| if *closed { circle_of(p, 0.01).map(|c| c.2) } else { None })
        .collect();
    if radii.len() == n {
        let rs = radii.iter().map(|r| fmt(*r)).collect::<Vec<_>>().join(", ");
        return format!("{} R = {rs}", plural(n, "окружность", "окружности", "окружностей"));
    }
    let straight = parts.iter().all(|(p, closed)| {
        let (Some(a), Some(b)) = (p.first(), p.last()) else { return false };
        let d = *b - *a;
        let l = d.len();
        !*closed && l > 1e-9 && p.iter().all(|q| (*q - *a).cross(d).len() / l <= 0.01 * l)
    });
    if straight {
        plural(n, "прямая", "прямые", "прямых")
    } else {
        plural(n, "кривая", "кривые", "кривых")
    }
}

/// Пояснение к шагу `k` построения.
pub fn describe_step(b: &Build, k: usize, na: &str, nb: &str) -> String {
    let Some(s) = b.steps.get(k) else { return String::new() };
    let mn = b.med_name(k);
    let what = match (b.method, s.med) {
        (InterMethod::Planes(ax), Med::Plane(pl)) => {
            let (kind, c) = match ax {
                Axis::Z => ("горизонтальная", "z"),
                Axis::Y => ("фронтальная", "y"),
                Axis::X => ("профильная", "x"),
            };
            format!("{mn} — {kind} плоскость уровня, {c} = {}", fmt(pl.d))
        }
        (_, Med::Sphere(_, r)) => format!("{mn} — сфера с центром O, R = {}", fmt(r)),
        _ => mn.clone(),
    };
    let first = b.first_point(k);
    let nums: Vec<String> = (first..first + s.pts.len()).map(|i| i.to_string()).collect();
    let pts = match (s.pts.len(), s.key) {
        (0, _) => "общих точек нет".to_string(),
        (1, true) => format!("опорная точка {}", nums[0]),
        (_, true) => format!("опорные точки {}", nums.join(", ")),
        (1, false) => format!("точка {}", nums[0]),
        (_, false) => format!("точки {}", nums.join(", ")),
    };
    format!(
        "{what}.\n{na} ∩ {mn}: {};\n{nb} ∩ {mn}: {};\nпересечение этих линий — {pts}.",
        shape(&s.sec_a),
        shape(&s.sec_b)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{default_meds, Scene};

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
        let l = s.add(
            "l".into(),
            Def::SurfInter { a: cone, b: cyl, method: InterMethod::Spheres, meds: default_meds(), step: 0 },
        );
        (s, l)
    }

    #[test]
    fn axes_and_center() {
        let (s, l) = cone_cyl();
        let g = s.evaluate();
        let Def::SurfInter { a, b, .. } = s.get(l).unwrap().def else { panic!() };
        let c = sphere_center(&s, &g, a, b).unwrap();
        assert!((c - V3::new(100.0, 45.0, 25.0)).len() < 1e-6, "{c:?}");
        // вертикальный конус и горизонтальный цилиндр: горизонтальные плоскости дают
        // окружности и образующие
        assert_eq!(suggest(&s, &g, a, b), InterMethod::Planes(Axis::Z));
    }

    #[test]
    fn spheres_cut_circles_and_points_lie_on_both() {
        let (s, l) = cone_cyl();
        let g = s.evaluate();
        let b = for_object(&s, &g, l).unwrap().unwrap();
        assert_eq!(b.method, InterMethod::Spheres);
        assert!(b.steps.len() >= default_meds() + 2, "{}", b.steps.len());
        assert!(b.steps.iter().filter(|s| s.key).count() >= 2);
        let c = b.center.unwrap();
        for st in &b.steps {
            let Med::Sphere(_, r) = st.med else { panic!() };
            for p in &st.pts {
                assert!(((*p - c).len() - r).abs() < 1e-3 * r, "точка не на сфере");
            }
            // сфера с центром на оси рассекает поверхность вращения по окружностям
            if !st.key {
                assert!(shape(&st.sec_a).contains("окружн"), "{}", shape(&st.sec_a));
                assert!(shape(&st.sec_b).contains("окружн"), "{}", shape(&st.sec_b));
                assert!(!st.pts.is_empty());
            }
        }
        let text = describe_step(&b, 0, "Λ", "Φ");
        assert!(text.contains("Σ₁") && text.contains("опорн"), "{text}");
    }

    #[test]
    fn level_planes() {
        let (mut s, l) = cone_cyl();
        if let Some(Def::SurfInter { method, .. }) = s.get_mut(l).map(|o| &mut o.def) {
            *method = InterMethod::Planes(Axis::Z);
        }
        let g = s.evaluate();
        let b = for_object(&s, &g, l).unwrap().unwrap();
        // опорные — высшая и низшая точки (z = 37 и 13), сверху вниз
        let Med::Plane(top) = b.steps[0].med else { panic!() };
        assert!((top.d - 37.0).abs() < 0.5, "{}", top.d);
        let mid = b.steps.iter().find(|s| !s.key).unwrap();
        assert!(shape(&mid.sec_a).starts_with("окружность"), "{}", shape(&mid.sec_a));
        assert!(shape(&mid.sec_b).contains("прям"), "{}", shape(&mid.sec_b));
        for p in &mid.pts {
            let Med::Plane(pl) = mid.med else { panic!() };
            assert!(pl.signed_dist(*p).abs() < 1e-6);
        }
    }

    #[test]
    fn demo_builds() {
        let s = Scene::demo_mediators();
        let g = s.evaluate();
        let mut methods = Vec::new();
        for o in &s.objects {
            if let Some(r) = for_object(&s, &g, o.id) {
                let b = r.unwrap_or_else(|e| panic!("{}: {e}", o.name));
                assert!(b.steps.iter().filter(|s| !s.key).all(|s| !s.pts.is_empty()), "{}", o.name);
                assert!(b.note.is_none(), "{:?}", b.note);
                methods.push(b.method);
            }
        }
        assert_eq!(methods, vec![InterMethod::Planes(Axis::Z), InterMethod::Spheres]);
    }

    #[test]
    fn old_files_load() {
        // сцены, сохранённые до появления способов, читаются без построения
        let d: Def = serde_json::from_str(r#"{"SurfInter":{"a":1,"b":2}}"#).unwrap();
        assert_eq!(d, Def::SurfInter { a: 1, b: 2, method: InterMethod::None, meds: default_meds(), step: 0 });
    }

    #[test]
    fn skew_axes_rejected() {
        let (mut s, l) = cone_cyl();
        // сдвинуть цилиндр: оси скрещиваются
        for o in &mut s.objects {
            if let Def::Point { p } = &mut o.def
                && (p.z - 25.0).abs() < 1e-9
            {
                p.y = 50.0;
            }
        }
        let g = s.evaluate();
        let r = for_object(&s, &g, l).unwrap();
        assert!(matches!(&r, Err(e) if e.contains("скрещиваются")), "{:?}", r.err());
    }
}
