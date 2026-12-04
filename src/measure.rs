//! Анализ в пространстве (3D): натуральные величины расстояний и углов.
//!
//! Измерения не входят в сцену: они не сохраняются, не влияют на построения
//! и не рисуются на эпюре — только в 3D-виде и в списке «Анализ 3D».

use crate::geom::*;
use crate::scene::{Geo, Id, Kind, Scene, fmt};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MKind {
    /// Длина отрезка, расстояние между точками или от точки до прямой.
    Dist,
    /// Угол между прямыми.
    Angle,
    /// Расстояние от точки до плоскости.
    PointPlane,
    /// Угол прямой с плоскостью.
    LinePlane,
    /// Угол между плоскостями.
    Planes,
}

impl MKind {
    pub fn title(self) -> &'static str {
        match self {
            MKind::Dist => "Длина / расстояние (3D)",
            MKind::Angle => "Угол между прямыми (3D)",
            MKind::PointPlane => "Расстояние от точки до плоскости (3D)",
            MKind::LinePlane => "Угол прямой с плоскостью (3D)",
            MKind::Planes => "Угол между плоскостями (3D)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Measure {
    pub kind: MKind,
    pub a: Id,
    pub b: Option<Id>,
}

/// Результат измерения для показа в 3D.
#[derive(Clone, Debug)]
pub struct MResult {
    pub text: String,
    /// Вспомогательные линии (перпендикуляры, дуги углов, линии пересечения).
    pub lines: Vec<(V3, V3)>,
    /// Место подписи.
    pub at: V3,
}

/// Шаг выбора объектов для измерения.
pub enum MStep {
    Wait,
    Done(Measure),
    Err(String),
}

/// Разобрать выбранные объекты: `(id, вид, это отрезок)`.
pub fn step(kind: MKind, picks: &[(Id, Kind, bool)]) -> MStep {
    use Kind::*;
    let k: Vec<Kind> = picks
        .iter()
        .map(|p| if p.1 == Aux { Plane } else { p.1 })
        .collect();
    let id = |i: usize| picks[i].0;
    let done = |a: Id, b: Option<Id>| MStep::Done(Measure { kind, a, b });
    match kind {
        MKind::Dist => match k[..] {
            [] | [Point] => MStep::Wait,
            [Linear] if picks[0].2 => done(id(0), None),
            [Linear] => MStep::Wait,
            [Point, Point] | [Point, Linear] => done(id(0), Some(id(1))),
            [Linear, Point] => done(id(1), Some(id(0))),
            [Point, Plane] => MStep::Done(Measure { kind: MKind::PointPlane, a: id(0), b: Some(id(1)) }),
            _ => MStep::Err("Укажите отрезок, две точки или точку и прямую".into()),
        },
        MKind::Angle => match k[..] {
            [] | [Linear] => MStep::Wait,
            [Linear, Linear] => done(id(0), Some(id(1))),
            _ => MStep::Err("Укажите две прямые (отрезка)".into()),
        },
        MKind::PointPlane => match k[..] {
            [] | [Point] | [Plane] => MStep::Wait,
            [Point, Plane] => done(id(0), Some(id(1))),
            [Plane, Point] => done(id(1), Some(id(0))),
            _ => MStep::Err("Укажите точку и плоскость".into()),
        },
        MKind::LinePlane => match k[..] {
            [] | [Linear] | [Plane] => MStep::Wait,
            [Linear, Plane] => done(id(0), Some(id(1))),
            [Plane, Linear] => done(id(1), Some(id(0))),
            _ => MStep::Err("Укажите прямую и плоскость".into()),
        },
        MKind::Planes => match k[..] {
            [] | [Plane] => MStep::Wait,
            [Plane, Plane] => done(id(0), Some(id(1))),
            _ => MStep::Err("Укажите две плоскости".into()),
        },
    }
}

fn deg(r: f64) -> String {
    format!("{}°", fmt(r.to_degrees()))
}

/// Дуга угла с вершиной `o` между единичными направлениями `u` и `w`.
fn arc(o: V3, u: V3, w: V3, r: f64) -> Vec<(V3, V3)> {
    let ang = u.dot(w).clamp(-1.0, 1.0).acos();
    if ang < 1e-6 {
        return Vec::new();
    }
    // ортонормированный базис в плоскости угла
    let v = (w - u * u.dot(w)).normalized();
    let n = 16;
    let pts: Vec<V3> = (0..=n)
        .map(|k| {
            let t = ang * k as f64 / n as f64;
            o + (u * t.cos() + v * t.sin()) * r
        })
        .collect();
    let mut out: Vec<(V3, V3)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
    out.push((o, o + u * r * 1.25));
    out.push((o, o + w * r * 1.25));
    out
}

/// Ближайшие точки двух прямых.
fn closest(a: Line3, b: Line3) -> Option<(V3, V3)> {
    let w0 = a.p - b.p;
    let (aa, bb, ab) = (a.d.dot(a.d), b.d.dot(b.d), a.d.dot(b.d));
    let (ad, bd) = (a.d.dot(w0), b.d.dot(w0));
    let den = aa * bb - ab * ab;
    if den.abs() < EPS * aa * bb {
        return None;
    }
    let s = (ab * bd - bb * ad) / den;
    let t = (aa * bd - ab * ad) / den;
    Some((a.p + a.d * s, b.p + b.d * t))
}

fn foot_on_line(p: V3, l: Line3) -> V3 {
    let t = (p - l.p).dot(l.d) / l.d.dot(l.d);
    l.p + l.d * t
}

/// Точка прямой, ближайшая к центру рабочего объёма (для подписей).
fn near_center(l: Line3, bx: &Aabb) -> V3 {
    foot_on_line((bx.min + bx.max) * 0.5, l)
}

pub fn eval(m: &Measure, scene: &Scene, geo: &HashMap<Id, Geo>, bx: &Aabb) -> Option<MResult> {
    let n = |id: Id| scene.get(id).map(|o| o.name.clone());
    let na = n(m.a)?;
    let nb = match m.b {
        Some(b) => n(b)?,
        None => String::new(),
    };
    let ga = geo.get(&m.a)?;
    let gb = m.b.and_then(|b| geo.get(&b));
    let r = ((bx.max - bx.min).len() * 0.06).max(1.0);
    let res = |text: String, lines: Vec<(V3, V3)>, at: V3| Some(MResult { text, lines, at });
    match m.kind {
        MKind::Dist => match (ga, gb) {
            (Geo::Segment(a, b), None) => res(
                format!("|{na}| = {}", fmt((*b - *a).len())),
                vec![(*a, *b)],
                (*a + *b) * 0.5,
            ),
            (Geo::Point(p), Some(Geo::Point(q))) => res(
                format!("|{na}{nb}| = {}", fmt((*q - *p).len())),
                vec![(*p, *q)],
                (*p + *q) * 0.5,
            ),
            (Geo::Point(p), Some(g)) => {
                let l = g.as_line()?;
                let f = foot_on_line(*p, l);
                res(
                    format!("d({na}, {nb}) = {}", fmt((*p - f).len())),
                    vec![(*p, f)],
                    (*p + f) * 0.5,
                )
            }
            _ => None,
        },
        MKind::PointPlane => {
            let p = ga.as_point()?;
            let pl = gb?.as_plane()?;
            let f = p - pl.n * pl.signed_dist(p);
            res(
                format!("d({na}, {nb}) = {}", fmt(pl.signed_dist(p).abs())),
                vec![(p, f)],
                (p + f) * 0.5,
            )
        }
        MKind::Angle => {
            let (a, b) = (ga.as_line()?, gb?.as_line()?);
            let u = a.d.normalized();
            let mut w = b.d.normalized();
            if u.dot(w) < 0.0 {
                w = -w;
            }
            let ang = u.dot(w).clamp(-1.0, 1.0).acos();
            match closest(a, b) {
                None => {
                    let f = foot_on_line(a.p, b);
                    res(
                        format!("{na} ∥ {nb}: угол 0°, расстояние {}", fmt((a.p - f).len())),
                        vec![(a.p, f)],
                        (a.p + f) * 0.5,
                    )
                }
                Some((pa, pb)) => {
                    let dist = (pa - pb).len();
                    let mut lines = arc(pa, u, w, r);
                    if dist > 1e-6 * (1.0 + r) {
                        // скрещивающиеся: общий перпендикуляр и параллельный перенос второй прямой
                        lines.push((pa, pb));
                        res(
                            format!("∠({na}, {nb}) = {} (скрещ., расстояние {})", deg(ang), fmt(dist)),
                            lines,
                            pa,
                        )
                    } else {
                        res(format!("∠({na}, {nb}) = {}", deg(ang)), lines, pa)
                    }
                }
            }
        }
        MKind::LinePlane => {
            let l = ga.as_line()?;
            let pl = gb?.as_plane()?;
            let d = l.d.normalized();
            let s = d.dot(pl.n).abs().min(1.0);
            let ang = s.asin();
            match intersect_line_plane(l, pl) {
                None => {
                    let f = l.p - pl.n * pl.signed_dist(l.p);
                    res(
                        format!("{na} ∥ {nb}: угол 0°, расстояние {}", fmt(pl.signed_dist(l.p).abs())),
                        vec![(l.p, f)],
                        (l.p + f) * 0.5,
                    )
                }
                Some(i) => {
                    // направление прямой «от плоскости» и его проекция на плоскость
                    let mut dd = d;
                    let c = foot_on_line((bx.min + bx.max) * 0.5, l);
                    if (c - i).dot(dd) < 0.0 {
                        dd = -dd;
                    }
                    let proj = dd - pl.n * dd.dot(pl.n);
                    let mut lines = Vec::new();
                    if proj.len() > 1e-9 {
                        let pj = proj.normalized();
                        lines.extend(arc(i, pj, dd, r));
                        // проекция прямой на плоскость
                        lines.push((i - pj * r * 2.0, i + pj * r * 2.5));
                    } else {
                        lines.push((i, i + dd * r * 1.5));
                    }
                    res(format!("∠({na}, {nb}) = {}", deg(ang)), lines, i)
                }
            }
        }
        MKind::Planes => {
            let (p1, p2) = (ga.as_plane()?, gb?.as_plane()?);
            let c = p1.n.dot(p2.n).abs().min(1.0);
            let ang = c.acos();
            match intersect_planes(p1, p2) {
                None => {
                    let p = near_center(Line3 { p: p1.n * p1.d, d: p1.n.any_perp() }, bx);
                    let f = p - p2.n * p2.signed_dist(p);
                    res(
                        format!("{na} ∥ {nb}: угол 0°, расстояние {}", fmt(p2.signed_dist(p).abs())),
                        vec![(p, f)],
                        (p + f) * 0.5,
                    )
                }
                Some(l) => {
                    let mut lines = Vec::new();
                    if let Some((a, b)) = bx.clip_line(l) {
                        lines.push((a, b));
                    }
                    let m0 = near_center(l, bx);
                    // линейный угол: перпендикуляры к линии пересечения в каждой плоскости
                    let mut u = p1.n.cross(l.d).normalized();
                    let mut w = p2.n.cross(l.d).normalized();
                    let center = (bx.min + bx.max) * 0.5;
                    if (center - m0).dot(u) < 0.0 {
                        u = -u;
                    }
                    if u.dot(w) < 0.0 {
                        w = -w;
                    }
                    lines.extend(arc(m0, u, w, r));
                    res(format!("∠({na}, {nb}) = {}", deg(ang)), lines, m0)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Def;

    #[test]
    fn measures() {
        let mut s = Scene::default();
        let a = s.add("A".into(), Def::Point { p: V3::new(0.0, 0.0, 0.0) });
        let b = s.add("B".into(), Def::Point { p: V3::new(3.0, 4.0, 0.0) });
        let c = s.add("C".into(), Def::Point { p: V3::new(0.0, 0.0, 5.0) });
        let ab = s.add("AB".into(), Def::Segment { a, b });
        let ac = s.add("AC".into(), Def::Segment { a, b: c });
        let pl = s.add("α".into(), Def::PlaneLevel { axis: crate::scene::Axis::Z, value: 0.0 });
        let g = s.evaluate();
        let bx = crate::common::work_box(&g);
        let ev = |k: MKind, a: Id, b: Option<Id>| eval(&Measure { kind: k, a, b }, &s, &g, &bx).unwrap().text;
        assert!(ev(MKind::Dist, ab, None).ends_with("= 5"));
        assert!(ev(MKind::Angle, ab, Some(ac)).contains("90°"));
        assert!(ev(MKind::PointPlane, c, Some(pl)).ends_with("= 5"));
        assert!(ev(MKind::LinePlane, ac, Some(pl)).contains("90°"));
        assert!(ev(MKind::LinePlane, ab, Some(pl)).contains("0°"));
    }
}
