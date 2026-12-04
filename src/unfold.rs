//! Развёртки: боковая поверхность призмы, пирамиды, цилиндра, конуса — пояс
//! четырёхугольников между нижним и верхним кольцом — раскладывается на плоскость
//! треугольник за треугольником по натуральным длинам рёбер; основания
//! пристраиваются к ребру пояса. Точки тела переносятся на развёртку по
//! барицентрическим координатам в своём треугольнике.

use crate::geom::V3;

pub type P2 = (f64, f64);

/// Пояс для развёртки.
pub struct Strip {
    pub bot: Vec<V3>,
    pub top: Vec<V3>,
    pub closed: bool,
    pub cap_bot: bool,
    pub cap_top: bool,
    /// Рисовать линии сгиба между гранями (многогранник), а не только контур.
    pub folds: bool,
    /// Имена вершин нижнего и верхнего кольца (для подписей), если есть.
    pub names: Option<(Vec<String>, Vec<String>)>,
}

/// Развёртка на чертеже.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub outline: Vec<(P2, P2)>,
    pub folds: Vec<(P2, P2)>,
    /// Треугольники тела и их образы на развёртке — для переноса точек.
    pub tris: Vec<([V3; 3], [P2; 3])>,
    pub labels: Vec<(P2, String)>,
}

fn sub(a: P2, b: P2) -> P2 {
    (a.0 - b.0, a.1 - b.1)
}
fn cross(a: P2, b: P2) -> f64 {
    a.0 * b.1 - a.1 * b.0
}
fn dist(a: P2, b: P2) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Точка на расстояниях `da` от A и `db` от B по другую сторону прямой AB от `r`.
fn place(a: P2, b: P2, da: f64, db: f64, r: P2) -> P2 {
    let d = dist(a, b);
    if da < 1e-12 {
        return a;
    }
    if db < 1e-12 {
        return b;
    }
    if d < 1e-12 {
        // A ≡ B: от A в сторону, противоположную r
        let v = sub(a, r);
        let l = v.0.hypot(v.1).max(1e-12);
        return (a.0 + v.0 / l * da, a.1 + v.1 / l * da);
    }
    let x = (da * da - db * db + d * d) / (2.0 * d);
    let h = (da * da - x * x).max(0.0).sqrt();
    let e = ((b.0 - a.0) / d, (b.1 - a.1) / d);
    let base = (a.0 + e.0 * x, a.1 + e.1 * x);
    let perp = (-e.1, e.0);
    let side = cross(sub(b, a), sub(r, a));
    let s = if side > 0.0 { -1.0 } else { 1.0 };
    (base.0 + perp.0 * h * s, base.1 + perp.1 * h * s)
}

pub fn unfold(s: &Strip) -> Result<Sheet, String> {
    let n = s.bot.len();
    if n < 2 || s.top.len() != n {
        return Err("мало вершин для развёртки".into());
    }
    let m = if s.closed { n } else { n - 1 };
    let bi = |k: usize| s.bot[k % n];
    let ti = |k: usize| s.top[k % n];
    let mut b2 = vec![(0.0, 0.0); m + 1];
    let mut t2 = vec![(0.0, 0.0); m + 1];
    // первое ребро вертикально (на чертеже ось y — вниз, пояс растёт вправо)
    t2[0] = (0.0, -(ti(0) - bi(0)).len());
    let mut sh = Sheet::default();
    for k in 0..m {
        let (b0, t0, b1, t1) = (bi(k), ti(k), bi(k + 1), ti(k + 1));
        let r = if k == 0 { (-1.0, -0.5) } else { t2[k - 1] };
        // при вырожденном ребре (вершина конуса) сторона — от предыдущей нижней точки
        let r = if dist(b2[k], t2[k]) < 1e-12 && k > 0 { b2[k - 1] } else { r };
        b2[k + 1] = place(b2[k], t2[k], (b1 - b0).len(), (b1 - t0).len(), r);
        t2[k + 1] = place(t2[k], b2[k + 1], (t1 - t0).len(), (t1 - b1).len(), b2[k]);
        sh.tris.push(([b0, t0, b1], [b2[k], t2[k], b2[k + 1]]));
        sh.tris.push(([t0, b1, t1], [t2[k], b2[k + 1], t2[k + 1]]));
    }
    let attach = m / 2;
    let push_edge = |v: &mut Vec<(P2, P2)>, a: P2, b: P2| {
        if dist(a, b) > 1e-9 {
            v.push((a, b));
        }
    };
    for k in 0..m {
        if !(s.cap_bot && k == attach) {
            push_edge(&mut sh.outline, b2[k], b2[k + 1]);
        }
        if !(s.cap_top && k == attach) {
            push_edge(&mut sh.outline, t2[k], t2[k + 1]);
        }
    }
    push_edge(&mut sh.outline, b2[0], t2[0]);
    push_edge(&mut sh.outline, b2[m], t2[m]);
    if s.folds {
        for k in 1..m {
            push_edge(&mut sh.folds, b2[k], t2[k]);
        }
    }
    // основания
    type Cap<'a> = (bool, &'a Vec<V3>, &'a [P2], &'a [P2]);
    let caps: Vec<Cap> = vec![(s.cap_bot, &s.bot, &b2[..], &t2[..]), (s.cap_top, &s.top, &t2[..], &b2[..])];
    for (ci, (on, ring, own, other)) in caps.into_iter().enumerate() {
        if !on || !s.closed {
            continue;
        }
        let (e0, e1) = (ring[attach % n], ring[(attach + 1) % n]);
        let el = (e1 - e0).len();
        if el < 1e-9 {
            continue;
        }
        let e = (e1 - e0) / el;
        let (a2, b2e) = (own[attach], own[attach + 1]);
        let ed = dist(a2, b2e).max(1e-12);
        let e2 = ((b2e.0 - a2.0) / ed, (b2e.1 - a2.1) / ed);
        let mut perp = (-e2.1, e2.0);
        // наружу — от пояса
        let away = sub(other[attach], a2);
        if perp.0 * away.0 + perp.1 * away.1 > 0.0 {
            perp = (-perp.0, -perp.1);
        }
        let map = |v: V3| {
            let r = v - e0;
            let u = r.dot(e);
            let w = (r - e * u).len();
            (a2.0 + e2.0 * u + perp.0 * w, a2.1 + e2.1 * u + perp.1 * w)
        };
        let q: Vec<P2> = ring.iter().map(|v| map(*v)).collect();
        for k in 0..n {
            let k1 = (k + 1) % n;
            if k == attach % n {
                push_edge(&mut sh.folds, q[k], q[k1]);
            } else {
                push_edge(&mut sh.outline, q[k], q[k1]);
            }
        }
        for k in 1..n - 1 {
            sh.tris.push(([ring[0], ring[k], ring[k + 1]], [q[0], q[k], q[k + 1]]));
        }
        if let Some((nb, nt)) = &s.names {
            let names = if ci == 0 { nb } else { nt };
            for (k, nm) in names.iter().enumerate() {
                if k != attach % n && k != (attach + 1) % n {
                    sh.labels.push((q[k], nm.clone()));
                }
            }
        }
    }
    if let Some((nb, nt)) = &s.names {
        for k in 0..=m {
            sh.labels.push((b2[k], nb[k % n].clone()));
        }
        let apex = s.top.iter().all(|p| (*p - s.top[0]).len() < 1e-12);
        for k in 0..=m {
            if !apex || k == 0 {
                sh.labels.push((t2[k], nt[k % n].clone()));
            }
        }
    }
    Ok(sh)
}

impl Sheet {
    pub fn shift(&mut self, d: P2) {
        let f = |p: &mut P2| {
            p.0 += d.0;
            p.1 += d.1;
        };
        for (a, b) in self.outline.iter_mut().chain(self.folds.iter_mut()) {
            f(a);
            f(b);
        }
        for (_, t) in &mut self.tris {
            t.iter_mut().for_each(f);
        }
        for (p, _) in &mut self.labels {
            f(p);
        }
    }

    /// Образы точки тела во всех треугольниках, которым она принадлежит (с допуском):
    /// на линии разреза и рёбрах, к которым пристроены основания, их несколько.
    fn images(&self, p: V3) -> Vec<(P2, f64)> {
        let mut all: Vec<(P2, f64)> = Vec::new();
        for (t3, t2) in &self.tris {
            let (e1, e2) = (t3[1] - t3[0], t3[2] - t3[0]);
            let nrm = e1.cross(e2);
            let a2 = nrm.dot(nrm);
            if a2 < 1e-24 {
                continue;
            }
            let r = p - t3[0];
            let q = r - nrm * (r.dot(nrm) / a2);
            let v = e1.cross(q).dot(nrm) / a2;
            let u = q.cross(e2).dot(nrm) / a2;
            let w = 1.0 - u - v;
            let (u, v, w) = (u.max(0.0), v.max(0.0), w.max(0.0));
            let s = u + v + w;
            let (u, v, w) = (u / s, v / s, w / s);
            let c = t3[0] * w + t3[1] * u + t3[2] * v;
            let d = (p - c).len();
            let x = (t2[0].0 * w + t2[1].0 * u + t2[2].0 * v, t2[0].1 * w + t2[1].1 * u + t2[2].1 * v);
            all.push((x, d));
        }
        let Some(best) = all.iter().map(|x| x.1).reduce(f64::min) else { return all };
        let tol = best + 1e-6 * (1.0 + p.len());
        let mut out: Vec<(P2, f64)> = Vec::new();
        for (x, d) in all {
            if d <= tol && !out.iter().any(|(y, _)| dist(*y, x) < 1e-6) {
                out.push((x, d));
            }
        }
        out
    }

    /// Образ точки тела на развёртке (по ближайшему треугольнику) и расстояние до него.
    pub fn map_point(&self, p: V3) -> Option<(P2, f64)> {
        self.images(p).into_iter().next()
    }

    /// Ломаная тела на развёртке. Каждая следующая точка берётся в том образе, где
    /// длина участка сохраняется (развёртка — изометрия); если такого нет — участок
    /// проходит через разрез, и линия разрывается.
    pub fn map_polyline(&self, pts: &[V3], closed: bool) -> Vec<Vec<P2>> {
        let mut p3 = pts.to_vec();
        if closed && !p3.is_empty() {
            p3.push(p3[0]);
        }
        let mut out: Vec<Vec<P2>> = Vec::new();
        // предыдущая точка: её текущий образ и все образы
        let mut prev: Option<(V3, P2, Vec<P2>)> = None;
        let good = |a: P2, b: P2, l3: f64| (dist(a, b) - l3).abs() <= 0.05 * l3 + 1e-6;
        for p in p3 {
            let im: Vec<P2> = self.images(p).into_iter().map(|x| x.0).collect();
            if im.is_empty() {
                continue;
            }
            let next = match &prev {
                Some((pp, pq, pim)) => {
                    let l3 = (p - *pp).len();
                    let best = |from: P2| {
                        im.iter().copied().map(|x| (x, (dist(from, x) - l3).abs())).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
                    };
                    match best(*pq).filter(|x| good(*pq, *x, l3)) {
                        // продолжаем линию
                        Some(x) => {
                            out.last_mut().unwrap().push(x);
                            x
                        }
                        // точка на разрезе: тот же участок от другого образа предыдущей точки
                        None => match pim.iter().copied().find_map(|f| best(f).filter(|x| good(f, *x, l3)).map(|x| (f, x))) {
                            Some((f, x)) => {
                                out.push(vec![f, x]);
                                x
                            }
                            None => {
                                out.push(vec![im[0]]);
                                im[0]
                            }
                        },
                    }
                }
                None => {
                    out.push(vec![im[0]]);
                    im[0]
                }
            };
            prev = Some((p, next, im));
        }
        out.retain(|l| l.len() >= 2);
        out
    }

    pub fn area(&self) -> f64 {
        self.tris.iter().map(|(_, t)| cross(sub(t[1], t[0]), sub(t[2], t[0])).abs() / 2.0).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surfaces as sf;

    fn area3(t: &[V3; 3]) -> f64 {
        (t[1] - t[0]).cross(t[2] - t[0]).len() / 2.0
    }

    #[test]
    fn cube_unfold_preserves_area() {
        let base = [V3::new(0.0, 0.0, 0.0), V3::new(10.0, 0.0, 0.0), V3::new(10.0, 10.0, 0.0), V3::new(0.0, 10.0, 0.0)];
        let pg = sf::prism(&base, V3::new(0.0, 0.0, 10.0));
        let s = Strip {
            bot: pg.bot.iter().map(|i| pg.verts[*i]).collect(),
            top: pg.top.iter().map(|i| pg.verts[*i]).collect(),
            closed: true,
            cap_bot: true,
            cap_top: true,
            folds: true,
            names: None,
        };
        let sh = unfold(&s).unwrap();
        assert!((sh.area() - 600.0).abs() < 1e-6, "{}", sh.area());
        // каждая грань — без искажений
        for (t3, t2) in &sh.tris {
            for k in 0..3 {
                let l3 = (t3[k] - t3[(k + 1) % 3]).len();
                assert!((l3 - dist(t2[k], t2[(k + 1) % 3])).abs() < 1e-9);
            }
            assert!((area3(t3) - cross(sub(t2[1], t2[0]), sub(t2[2], t2[0])).abs() / 2.0).abs() < 1e-9);
        }
        // боковая — полоса 40 × 10, развёрнутая без наложений: вершины низа на одной прямой
        let xs: Vec<f64> = sh.tris.iter().take(8).map(|(_, t)| t[0].1).collect();
        assert!(xs.iter().step_by(2).all(|y| y.abs() < 1e-9), "{xs:?}");
        // 7 рёбер сгиба: 3 боковых + 2 у оснований… и контур из 14 отрезков
        assert_eq!(sh.folds.len(), 5);
        assert_eq!(sh.outline.len(), 14);
    }

    #[test]
    fn pyramid_section_on_development() {
        let base = [V3::new(0.0, 0.0, 0.0), V3::new(40.0, 0.0, 0.0), V3::new(20.0, 30.0, 0.0)];
        let pg = sf::pyramid(&base, V3::new(20.0, 10.0, 40.0));
        let s = Strip {
            bot: base.to_vec(),
            top: vec![pg.verts[3]; 3],
            closed: true,
            cap_bot: true,
            cap_top: false,
            folds: true,
            names: None,
        };
        let sh = unfold(&s).unwrap();
        // горизонтальное сечение z = 20 — треугольник из середин боковых рёбер
        let mid: Vec<V3> = base.iter().map(|b| (*b + pg.verts[3]) * 0.5).collect();
        let lines = sh.map_polyline(&mid, true);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let l = &lines[0];
        assert_eq!(l.len(), 4);
        // длины участков сохраняются
        for k in 0..3 {
            let l3 = (mid[(k + 1) % 3] - mid[k]).len();
            assert!((dist(l[k], l[k + 1]) - l3).abs() < 1e-6);
        }
    }

    #[test]
    fn cone_unfold_is_sector() {
        // прямой круговой конус: R = 30, h = 40 → образующая 50, угол сектора 2π·30/50
        let c = sf::cone(&sf::circle(V3::new(0.0, 0.0, 0.0), V3::Z, 30.0, 96), true, V3::new(0.0, 0.0, 40.0));
        let nv = c.grid[0].len();
        let s = Strip {
            bot: c.grid.iter().map(|g| g[0]).collect(),
            top: c.grid.iter().map(|g| g[nv - 1]).collect(),
            closed: true,
            cap_bot: false,
            cap_top: false,
            folds: false,
            names: None,
        };
        let sh = unfold(&s).unwrap();
        // все нижние точки на окружности радиуса 50 вокруг вершины
        let top3 = V3::new(0.0, 0.0, 40.0);
        let (t3, t2) = &sh.tris[0];
        let apex = t2[(0..3).find(|k| (t3[*k] - top3).len() < 1e-9).unwrap()];
        for (_, t) in &sh.tris {
            for p in t {
                let d = dist(*p, apex);
                assert!(d < 1e-6 || (d - 50.0).abs() < 1e-6, "{d}");
            }
        }
        // угол сектора
        // угол сектора: длина дуги основания на развёртке = длина окружности основания
        let arc: f64 = sh
            .tris
            .iter()
            .flat_map(|(t3, t2)| (0..3).map(move |k| (t3, t2, k)))
            .filter(|(t3, _, k)| (t3[*k] - top3).len() > 1e-9 && (t3[(*k + 1) % 3] - top3).len() > 1e-9)
            .map(|(_, t2, k)| dist(t2[k], t2[(k + 1) % 3]))
            .sum();
        let angle = arc / 50.0;
        let want = std::f64::consts::TAU * 30.0 / 50.0;
        assert!((angle - want).abs() < 0.01, "{angle} {want}");
        // перенос точки: середина образующей — на расстоянии 25 от вершины
        let p = (c.grid[10][0] + c.grid[10][nv - 1]) * 0.5;
        let (q, d) = sh.map_point(p).unwrap();
        assert!(d < 1e-6 && (dist(q, apex) - 25.0).abs() < 1e-6);
    }
}
