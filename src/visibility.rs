//! Видимость на эпюре: непрозрачные плоские фигуры и поверхности закрывают
//! участки линий. Наблюдатель смотрит на поле по его нормали `Frame::n`
//! (над π₁, перед π₂, слева от π₃…), глубина точки — `p·n` (больше — ближе).

use crate::geom::V3;
use crate::scene::{Frame, Geo, Id};
use std::collections::HashMap;

struct Tri {
    p: [(f64, f64); 3],
    d: [f64; 3],
    owner: Id,
    lo: (f64, f64),
    hi: (f64, f64),
}

/// Непрозрачные треугольники одного поля проекций.
pub struct Occluders {
    frame: Frame,
    tris: Vec<Tri>,
    /// Равномерная сетка для быстрого отбора треугольников.
    lo: (f64, f64),
    cell: f64,
    n: usize,
    cells: Vec<Vec<u32>>,
    eps: f64,
    eps_own: f64,
    /// Сдвиг отрезка в стороны при проверке (см. `hidden`).
    margin: f64,
    /// Метки «треугольник уже проверен» (номер запроса) — вместо множества на каждый вызов.
    mark: std::cell::RefCell<(u32, Vec<u32>)>,
}

/// Треугольники непрозрачных объектов: фигура плоскости (веером) и ячейки сетки поверхности.
pub fn opaque_triangles(geo: &HashMap<Id, Geo>, visible: &dyn Fn(Id) -> bool) -> Vec<([V3; 3], Id)> {
    let mut out = Vec::new();
    for (id, g) in geo {
        if !visible(*id) {
            continue;
        }
        match g {
            Geo::Plane(_, pts) if pts.len() >= 3 => {
                for i in 1..pts.len() - 1 {
                    out.push(([pts[0], pts[i], pts[i + 1]], *id));
                }
            }
            Geo::Surface(sg) => out.extend(crate::sections::surf_tris(sg).into_iter().map(|t| (t, *id))),
            Geo::Poly(pg) => out.extend(pg.tris().into_iter().map(|t| (t, *id))),
            _ => {}
        }
    }
    out
}

fn cross2(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

impl Occluders {
    pub fn new(frame: Frame, tris3: &[([V3; 3], Id)]) -> Occluders {
        let mut tris = Vec::with_capacity(tris3.len());
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        let (mut lo3, mut hi3) = (V3::new(f64::MAX, f64::MAX, f64::MAX), V3::new(f64::MIN, f64::MIN, f64::MIN));
        for (t, owner) in tris3 {
            for p in t {
                lo3 = V3::new(lo3.x.min(p.x), lo3.y.min(p.y), lo3.z.min(p.z));
                hi3 = V3::new(hi3.x.max(p.x), hi3.y.max(p.y), hi3.z.max(p.z));
            }
            let mut p = t.map(|v| frame.st(v));
            let mut d = t.map(|v| v.dot(frame.n));
            let area = cross2(p[0], p[1], p[2]);
            let scale = (0..3)
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % 3]);
                    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
                })
                .fold(0.0, f64::max);
            // ребром к наблюдателю — ничего не закрывает
            if area.abs() <= 1e-9 * scale || scale == 0.0 {
                continue;
            }
            if area < 0.0 {
                p.swap(1, 2);
                d.swap(1, 2);
            }
            let tlo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
            let thi = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
            lo = (lo.0.min(tlo.0), lo.1.min(tlo.1));
            hi = (hi.0.max(thi.0), hi.1.max(thi.1));
            tris.push(Tri { p, d, owner: *owner, lo: tlo, hi: thi });
        }
        let size = if tris.is_empty() { 1.0 } else { (hi3 - lo3).len().max(1e-9) };
        let n = ((tris.len() as f64).sqrt() as usize).clamp(1, 64);
        let cell = ((hi.0 - lo.0).max(hi.1 - lo.1) / n as f64).max(1e-9);
        let mut cells = vec![Vec::new(); n * n];
        let idx = |v: f64, o: f64| (((v - o) / cell).floor().max(0.0) as usize).min(n - 1);
        for (k, t) in tris.iter().enumerate() {
            for i in idx(t.lo.0, lo.0)..=idx(t.hi.0, lo.0) {
                for j in idx(t.lo.1, lo.1)..=idx(t.hi.1, lo.1) {
                    cells[i * n + j].push(k as u32);
                }
            }
        }
        let mark = std::cell::RefCell::new((0, vec![0; tris.len()]));
        Occluders { frame, tris, lo, cell, n, cells, eps: 1e-4 * size, eps_own: 4e-3 * size, margin: 1e-6 * size, mark }
    }

    /// Закрытые участки отрезка AB: отсортированные непересекающиеся интервалы параметра t ∈ [0, 1].
    ///
    /// Отрезок, лежащий на ребре сетки, закрыт, только если треугольники есть по обе его
    /// стороны (внутреннее ребро), а не с одной (край проекции — например, очерк сферы):
    /// поэтому проверяются два слегка сдвинутых в стороны отрезка и берётся общее.
    pub fn hidden(&self, a: V3, b: V3, own: Id) -> Vec<(f64, f64)> {
        if self.tris.is_empty() {
            return vec![];
        }
        let (pa, pb) = (self.frame.st(a), self.frame.st(b));
        let (da, db) = (a.dot(self.frame.n), b.dot(self.frame.n));
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let l = dx.hypot(dy);
        if l < 1e-12 {
            return self.hidden_2d(pa, pb, da, db, own);
        }
        let (ox, oy) = (-dy / l * self.margin, dx / l * self.margin);
        let sh = |p: (f64, f64), k: f64| (p.0 + ox * k, p.1 + oy * k);
        let h1 = self.hidden_2d(sh(pa, 1.0), sh(pb, 1.0), da, db, own);
        if h1.is_empty() {
            return h1;
        }
        let h2 = self.hidden_2d(sh(pa, -1.0), sh(pb, -1.0), da, db, own);
        intersect(&h1, &h2)
    }

    fn hidden_2d(&self, pa: (f64, f64), pb: (f64, f64), da: f64, db: f64, own: Id) -> Vec<(f64, f64)> {
        let (slo, shi) = ((pa.0.min(pb.0), pa.1.min(pb.1)), (pa.0.max(pb.0), pa.1.max(pb.1)));
        let idx = |v: f64, o: f64| ((v - o) / self.cell).floor();
        let (i0, i1) = (idx(slo.0, self.lo.0), idx(shi.0, self.lo.0));
        let (j0, j1) = (idx(slo.1, self.lo.1), idx(shi.1, self.lo.1));
        let nn = self.n as f64;
        if i1 < 0.0 || j1 < 0.0 || i0 >= nn || j0 >= nn {
            return vec![];
        }
        let cl = |v: f64| v.clamp(0.0, nn - 1.0) as usize;
        let mut mark = self.mark.borrow_mut();
        let (stamp, seen) = &mut *mark;
        *stamp = stamp.wrapping_add(1);
        if *stamp == 0 {
            seen.iter_mut().for_each(|m| *m = 0);
            *stamp = 1;
        }
        let st = *stamp;
        let mut out: Vec<(f64, f64)> = Vec::new();
        let dir = (pb.0 - pa.0, pb.1 - pa.1);
        for i in cl(i0)..=cl(i1) {
            for j in cl(j0)..=cl(j1) {
                for &k in &self.cells[i * self.n + j] {
                    if seen[k as usize] == st {
                        continue;
                    }
                    seen[k as usize] = st;
                    let t = &self.tris[k as usize];
                    if t.hi.0 < slo.0 || t.lo.0 > shi.0 || t.hi.1 < slo.1 || t.lo.1 > shi.1 {
                        continue;
                    }
                    // отсечение отрезка треугольником (Кирус — Бек)
                    let (mut t0, mut t1) = (0.0f64, 1.0f64);
                    let mut ok = true;
                    for e in 0..3 {
                        let (u, v) = (t.p[e], t.p[(e + 1) % 3]);
                        // внутри: cross(u, v, p) ≥ 0
                        let f0 = cross2(u, v, pa);
                        let df = (v.0 - u.0) * dir.1 - (v.1 - u.1) * dir.0;
                        if df.abs() < 1e-15 {
                            if f0 < 0.0 {
                                ok = false;
                                break;
                            }
                            continue;
                        }
                        let tc = -f0 / df;
                        if df > 0.0 {
                            t0 = t0.max(tc);
                        } else {
                            t1 = t1.min(tc);
                        }
                        if t0 >= t1 {
                            ok = false;
                            break;
                        }
                    }
                    if !ok || t1 - t0 < 1e-9 {
                        continue;
                    }
                    // разность глубин g(t) = треугольник − отрезок линейна на [t0, t1]
                    let g = |tt: f64| {
                        let q = (pa.0 + dir.0 * tt, pa.1 + dir.1 * tt);
                        let area = cross2(t.p[0], t.p[1], t.p[2]);
                        let w0 = cross2(t.p[1], t.p[2], q) / area;
                        let w1 = cross2(t.p[2], t.p[0], q) / area;
                        let w2 = 1.0 - w0 - w1;
                        w0 * t.d[0] + w1 * t.d[1] + w2 * t.d[2] - (da + (db - da) * tt)
                    };
                    let eps = if t.owner == own { self.eps_own } else { self.eps };
                    let (g0, g1) = (g(t0) - eps, g(t1) - eps);
                    let iv = if g0 > 0.0 && g1 > 0.0 {
                        (t0, t1)
                    } else if g0 > 0.0 {
                        (t0, t0 + (t1 - t0) * g0 / (g0 - g1))
                    } else if g1 > 0.0 {
                        (t0 + (t1 - t0) * g0 / (g0 - g1), t1)
                    } else {
                        continue;
                    };
                    if iv.1 - iv.0 > 1e-9 {
                        out.push(iv);
                    }
                }
            }
        }
        merge(out)
    }

    /// Ломаная, разбитая на видимые и невидимые куски: (видим ли, точки).
    pub fn split_polyline(&self, pts: &[V3], own: Id) -> Vec<(bool, Vec<V3>)> {
        let mut runs: Vec<(bool, Vec<V3>)> = Vec::new();
        let mut push = |vis: bool, a: V3, b: V3| match runs.last_mut() {
            Some((v, r)) if *v == vis && r.last().is_some_and(|l| (*l - a).len() < 1e-12) => r.push(b),
            _ => runs.push((vis, vec![a, b])),
        };
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let at = |t: f64| a + (b - a) * t;
            let mut t = 0.0;
            for (h0, h1) in self.hidden(a, b, own) {
                if h0 > t {
                    push(true, at(t), at(h0));
                }
                push(false, at(h0), at(h1));
                t = h1;
            }
            if t < 1.0 {
                push(true, at(t), b);
            }
        }
        runs
    }
}

/// Склейка отрезков (a, b) в ломаные по совпадающим концам — для непрерывного штриха.
pub fn chain(segs: &[(V3, V3)]) -> Vec<Vec<V3>> {
    let mut out: Vec<Vec<V3>> = Vec::new();
    let same = |a: V3, b: V3| (a - b).len() < 1e-9 * (1.0 + a.len());
    'seg: for &(a, b) in segs {
        // сначала последняя ломаная — обычно отрезки идут подряд
        for l in out.iter_mut().rev() {
            let (f, e) = (l[0], l[l.len() - 1]);
            if same(e, a) {
                l.push(b);
            } else if same(e, b) {
                l.push(a);
            } else if same(f, b) {
                l.insert(0, a);
            } else if same(f, a) {
                l.insert(0, b);
            } else {
                continue;
            }
            continue 'seg;
        }
        out.push(vec![a, b]);
    }
    out
}

fn intersect(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for x in a {
        for y in b {
            let (lo, hi) = (x.0.max(y.0), x.1.min(y.1));
            if hi - lo > 1e-6 {
                out.push((lo, hi));
            }
        }
    }
    out
}

fn merge(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in v {
        match out.last_mut() {
            Some(l) if a <= l.1 + 1e-9 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    // крошечные «окна» видимости между закрытыми участками — шум триангуляции
    out.retain(|(a, b)| b - a > 1e-6);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Proj;

    fn tri_scene() -> Vec<([V3; 3], Id)> {
        // горизонтальный треугольник z = 10
        vec![([V3::new(0.0, 0.0, 10.0), V3::new(40.0, 0.0, 10.0), V3::new(0.0, 40.0, 10.0)], 1)]
    }

    #[test]
    fn line_below_triangle_is_hidden_on_h_visible_on_v() {
        let tris = tri_scene();
        let h = Occluders::new(Frame::main(Proj::H), &tris);
        let v = Occluders::new(Frame::main(Proj::V), &tris);
        // горизонталь z = 5 под треугольником, x от −10 до 30, y = 5
        let (a, b) = (V3::new(-10.0, 5.0, 5.0), V3::new(30.0, 5.0, 5.0));
        let hid = h.hidden(a, b, 99);
        assert_eq!(hid.len(), 1);
        // треугольник при y = 5 занимает x ∈ [0, 35] → t ∈ [0.25, 1]
        assert!((hid[0].0 - 0.25).abs() < 1e-4 && (hid[0].1 - 1.0).abs() < 1e-9, "{hid:?}");
        // на π₂ треугольник проецируется в отрезок — ничего не закрывает
        assert!(v.hidden(a, b, 99).is_empty());
        // над треугольником — видна
        let (a2, b2) = (V3::new(-10.0, 5.0, 15.0), V3::new(30.0, 5.0, 15.0));
        assert!(h.hidden(a2, b2, 99).is_empty());
    }

    #[test]
    fn piercing_line_switches_at_intersection() {
        let tris = tri_scene();
        let h = Occluders::new(Frame::main(Proj::H), &tris);
        // наклонная прямая протыкает плоскость z = 10 в точке x = 10
        let (a, b) = (V3::new(0.0, 5.0, 0.0), V3::new(20.0, 5.0, 20.0));
        let hid = h.hidden(a, b, 99);
        assert_eq!(hid.len(), 1);
        assert!(hid[0].0.abs() < 1e-4 && (hid[0].1 - 0.5).abs() < 1e-3, "{hid:?}");
        // прямая в самой плоскости — видима
        assert!(h.hidden(V3::new(1.0, 1.0, 10.0), V3::new(20.0, 10.0, 10.0), 99).is_empty());
        // стороны своей фигуры — видимы
        assert!(h.hidden(V3::new(0.0, 0.0, 10.0), V3::new(40.0, 0.0, 10.0), 1).is_empty());
    }

    #[test]
    fn cylinder_back_is_hidden() {
        let sg = crate::surfaces::SurfGeo {
            grid: (0..48)
                .map(|i| {
                    let a = i as f64 / 48.0 * std::f64::consts::TAU;
                    vec![V3::new(20.0 * a.cos(), 20.0 * a.sin(), 0.0), V3::new(20.0 * a.cos(), 20.0 * a.sin(), 50.0)]
                })
                .collect(),
            ruled: true,
            closed_u: true,
        };
        let mut geo = HashMap::new();
        geo.insert(7, Geo::Surface(Box::new(sg.clone())));
        let tris = opaque_triangles(&geo, &|_| true);
        let v = Occluders::new(Frame::main(Proj::V), &tris);
        // образующая сзади (y = −20) закрыта, спереди (y = 20) видна
        let back = v.hidden(sg.grid[36][0], sg.grid[36][1], 7);
        assert!(back.len() == 1 && back[0].0 < 1e-6 && back[0].1 > 1.0 - 1e-6, "{back:?}");
        assert!(v.hidden(sg.grid[12][0], sg.grid[12][1], 7).is_empty());
        // окружность на поверхности на середине высоты: передняя половина видна, задняя — нет
        let ring: Vec<V3> = (0..=48).map(|i| (sg.grid[i % 48][0] + sg.grid[i % 48][1]) * 0.5).collect();
        let runs = v.split_polyline(&ring, 99);
        let len = |vis: bool| -> f64 {
            runs.iter().filter(|r| r.0 == vis).flat_map(|r| r.1.windows(2).map(|w| (w[1] - w[0]).len())).sum()
        };
        let (lv, lh) = (len(true), len(false));
        assert!((lv - lh).abs() < 0.05 * (lv + lh), "{lv} {lh}");
        // ось цилиндра внутри — закрыта на π₂
        let axis = v.hidden(V3::new(0.0, 0.0, 5.0), V3::new(0.0, 0.0, 45.0), 99);
        assert_eq!(axis.len(), 1);
    }

    #[test]
    fn competing_points_of_skew_lines() {
        use crate::view2d::competing;
        // скрещивающиеся: AB при z = 0 вдоль x, CD при z = 10 вдоль y
        let l1 = (V3::new(0.0, 10.0, 0.0), V3::new(40.0, 10.0, 0.0));
        let l2 = (V3::new(20.0, 0.0, 10.0), V3::new(20.0, 30.0, 10.0));
        let (p1, p2) = competing(&Frame::main(Proj::H), l1, l2).unwrap();
        // на π₁ совпадают точки (20, 10, 0) и (20, 10, 10): видна верхняя — на CD
        assert!((p1 - V3::new(20.0, 10.0, 0.0)).len() < 1e-9 && (p2 - V3::new(20.0, 10.0, 10.0)).len() < 1e-9);
        // на π₂ CD — фронтально-проецирующая (проекция — точка): конкурирующих точек нет
        assert!(competing(&Frame::main(Proj::V), l1, l2).is_none());
        // пересекающиеся прямые: точки совпадают
        let l3 = (V3::new(20.0, 0.0, 0.0), V3::new(20.0, 30.0, 0.0));
        let (a, b) = competing(&Frame::main(Proj::H), l1, l3).unwrap();
        assert!((a - b).len() < 1e-9);
    }

    #[test]
    fn chain_joins_segments() {
        let p = |x: f64| V3::new(x, 0.0, 0.0);
        let c = chain(&[(p(0.0), p(1.0)), (p(5.0), p(6.0)), (p(2.0), p(1.0)), (p(2.0), p(3.0))]);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], vec![p(0.0), p(1.0), p(2.0), p(3.0)]);
    }

    #[test]
    fn sphere_outline_visible() {
        let sg = crate::surfaces::sphere(V3::new(0.0, 0.0, 30.0), 24.0);
        let mut geo = HashMap::new();
        geo.insert(3, Geo::Surface(Box::new(sg.clone())));
        let tris = opaque_triangles(&geo, &|_| true);
        for pr in [Proj::H, Proj::V, Proj::W] {
            let f = Frame::main(pr);
            let o = Occluders::new(f, &tris);
            let sil = sg.silhouette(f.n, &sg.normals());
            let hidden = sil.iter().filter(|(a, b)| !o.hidden(*a, *b, 3).is_empty()).count();
            assert_eq!(hidden, 0, "{pr:?}: {hidden} из {}", sil.len());
        }
    }

    #[test]
    fn two_triangles_intersect() {
        // два треугольника, пересекающиеся по прямой: стороны одного частично под другим
        let mut tris = tri_scene();
        tris.push(([V3::new(5.0, 5.0, 0.0), V3::new(30.0, 5.0, 20.0), V3::new(5.0, 30.0, 20.0)], 2));
        let h = Occluders::new(Frame::main(Proj::H), &tris);
        // сторона второго (5,5,0)-(30,5,20) ниже первого до z = 10, т.е. до середины
        let hid = h.hidden(V3::new(5.0, 5.0, 0.0), V3::new(30.0, 5.0, 20.0), 2);
        assert_eq!(hid.len(), 1);
        assert!(hid[0].0 < 1e-9 && (hid[0].1 - 0.5).abs() < 1e-3, "{hid:?}");
    }
}
