//! Позиционные задачи с поверхностями: сечение плоскостью, пересечение прямой
//! с поверхностью, линия пересечения двух поверхностей. Поверхность задана
//! сеткой; считаем по её треугольникам (та же триангуляция, что и для видимости).

use crate::geom::{Plane3, V3};
use crate::surfaces::SurfGeo;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

pub type Tri = [V3; 3];

/// Ломаные: (точки, замкнута ли).
pub type Polylines = Vec<(Vec<V3>, bool)>;

/// Треугольники сетки поверхности: каждая ячейка — два треугольника.
pub fn surf_tris(sg: &SurfGeo) -> Vec<Tri> {
    let nv = sg.grid.first().map(|c| c.len()).unwrap_or(0);
    let mut out = Vec::new();
    for (i0, i1) in sg.cells_u() {
        for j in 0..nv.saturating_sub(1) {
            let (a, b, c, d) = (sg.grid[i0][j], sg.grid[i1][j], sg.grid[i1][j + 1], sg.grid[i0][j + 1]);
            out.push([a, b, c]);
            out.push([a, c, d]);
        }
    }
    out
}

/// Треугольники тела: поверхности (сетка) или многогранника (грани).
pub fn solid_tris(g: &crate::scene::Geo) -> Option<Vec<Tri>> {
    match g {
        crate::scene::Geo::Surface(sg) => Some(surf_tris(sg)),
        crate::scene::Geo::Poly(pg) => Some(pg.tris()),
        _ => None,
    }
}

fn bbox(t: &Tri) -> (V3, V3) {
    (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
}

fn scale_of(tris: &[Tri]) -> f64 {
    let (mut lo, mut hi) = (V3::new(f64::MAX, f64::MAX, f64::MAX), V3::new(f64::MIN, f64::MIN, f64::MIN));
    for t in tris {
        let (a, b) = bbox(t);
        lo = lo.min(a);
        hi = hi.max(b);
    }
    if tris.is_empty() { 1.0 } else { (hi - lo).len().max(1e-9) }
}

fn lex_less(a: V3, b: V3) -> bool {
    (a.x, a.y, a.z) < (b.x, b.y, b.z)
}

/// Точка пересечения ребра с поверхностью f = 0 (значения f на концах разных знаков).
/// Ребро берётся в каноническом порядке концов, поэтому у соседних треугольников
/// точка на общем ребре получается побитово одинаковой — ломаные склеиваются точно.
fn edge_cross(a: V3, b: V3, f: &impl Fn(V3) -> f64) -> V3 {
    let (a, b) = if lex_less(a, b) { (a, b) } else { (b, a) };
    let (da, db) = (f(a), f(b));
    a + (b - a) * (da / (da - db))
}

/// Сечение сетки плоскостью.
pub fn slice(tris: &[Tri], pl: Plane3) -> Polylines {
    slice_by(tris, |p| pl.signed_dist(p))
}

/// Сечение сетки неявной поверхностью f(p) = 0 (плоскостью, сферой…).
/// Точка с f = 0 считается лежащей «над» поверхностью (без вырожденных случаев).
pub fn slice_by(tris: &[Tri], f: impl Fn(V3) -> f64) -> Polylines {
    let mut segs = Vec::new();
    for t in tris {
        let s = t.map(|p| f(p) >= 0.0);
        if s[0] == s[1] && s[1] == s[2] {
            continue;
        }
        let mut pts = Vec::with_capacity(2);
        for e in 0..3 {
            let (i, j) = (e, (e + 1) % 3);
            if s[i] != s[j] {
                pts.push(edge_cross(t[i], t[j], &f));
            }
        }
        if pts.len() == 2 {
            segs.push((pts[0], pts[1]));
        }
    }
    chain(&segs, 1e-7 * scale_of(tris))
}

/// Параметры точек пересечения прямой p + d·t с сеткой (по возрастанию, без повторов на общих рёбрах).
pub fn line_hits(tris: &[Tri], p: V3, d: V3) -> Vec<f64> {
    let mut ts = Vec::new();
    for t in tris {
        let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-14 * e1.len() * e2.len() * d.len() {
            continue;
        }
        let s = p - t[0];
        let u = s.dot(h) / det;
        let q = s.cross(e1);
        let v = d.dot(q) / det;
        let tol = 1e-9;
        if u < -tol || v < -tol || u + v > 1.0 + tol {
            continue;
        }
        ts.push(e2.dot(q) / det);
    }
    ts.sort_by(f64::total_cmp);
    let eps = 1e-7 * scale_of(tris) / d.len().max(1e-12);
    ts.dedup_by(|a, b| (*a - *b).abs() < eps);
    ts
}

/// Равномерная пространственная сетка для отбора треугольников по габариту.
struct Grid3 {
    lo: V3,
    cell: f64,
    n: usize,
    cells: HashMap<(usize, usize, usize), Vec<u32>>,
}

impl Grid3 {
    fn new(tris: &[Tri]) -> Grid3 {
        let (mut lo, mut hi) = (V3::new(f64::MAX, f64::MAX, f64::MAX), V3::new(f64::MIN, f64::MIN, f64::MIN));
        for t in tris {
            let (a, b) = bbox(t);
            lo = lo.min(a);
            hi = hi.max(b);
        }
        let n = ((tris.len() as f64).cbrt() as usize).clamp(1, 32);
        let ext = (hi - lo).x.max((hi - lo).y).max((hi - lo).z);
        let cell = (ext / n as f64).max(1e-9);
        let mut g = Grid3 { lo, cell, n, cells: HashMap::new() };
        for (k, t) in tris.iter().enumerate() {
            let (a, b) = bbox(t);
            let (i0, i1) = (g.idx(a), g.idx(b));
            for i in i0.0..=i1.0 {
                for j in i0.1..=i1.1 {
                    for l in i0.2..=i1.2 {
                        g.cells.entry((i, j, l)).or_default().push(k as u32);
                    }
                }
            }
        }
        g
    }
    fn idx(&self, p: V3) -> (usize, usize, usize) {
        let f = |v: f64, o: f64| (((v - o) / self.cell).floor().max(0.0) as usize).min(self.n - 1);
        (f(p.x, self.lo.x), f(p.y, self.lo.y), f(p.z, self.lo.z))
    }
}

fn inside(t: &Tri, n: V3, p: V3, tol: f64) -> bool {
    (0..3).all(|e| (t[(e + 1) % 3] - t[e]).cross(p - t[e]).dot(n) >= -tol)
}

/// Отрезок пересечения двух треугольников (если есть).
fn tri_tri(a: &Tri, pa: &Plane3, b: &Tri, pb: &Plane3, tol: f64) -> Option<(V3, V3)> {
    let mut pts: Vec<V3> = Vec::with_capacity(4);
    for (t, other, op) in [(a, b, pb), (b, a, pa)] {
        let s = t.map(|p| op.signed_dist(p) >= 0.0);
        if s[0] == s[1] && s[1] == s[2] {
            return None;
        }
        let n = (other[1] - other[0]).cross(other[2] - other[0]);
        for e in 0..3 {
            let (i, j) = (e, (e + 1) % 3);
            if s[i] != s[j] {
                let x = edge_cross(t[i], t[j], &|p| op.signed_dist(p));
                if inside(other, n, x, tol * n.len()) {
                    pts.push(x);
                }
            }
        }
    }
    if pts.len() < 2 {
        return None;
    }
    // два самых удалённых друг от друга
    let mut best = (0, 1, -1.0);
    for i in 0..pts.len() {
        for j in i + 1..pts.len() {
            let d = (pts[i] - pts[j]).len();
            if d > best.2 {
                best = (i, j, d);
            }
        }
    }
    (best.2 > 1e-12).then(|| (pts[best.0], pts[best.1]))
}

/// Линия пересечения двух сеток.
pub fn mesh_mesh(a: &[Tri], b: &[Tri]) -> Polylines {
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in a.iter().chain([[V3::ZERO; 3]].iter()).chain(b) {
            for p in t {
                p.x.to_bits().hash(&mut h);
                p.y.to_bits().hash(&mut h);
                p.z.to_bits().hash(&mut h);
            }
        }
        h.finish()
    };
    thread_local! {
        static CACHE: RefCell<HashMap<u64, Polylines>> = RefCell::new(HashMap::new());
    }
    if let Some(r) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return r;
    }
    let scale = scale_of(a).max(scale_of(b));
    let tol = 1e-9 * scale;
    let plane = |t: &Tri| Plane3::from_points(t[0], t[1], t[2]);
    let pb: Vec<Option<Plane3>> = b.iter().map(plane).collect();
    let grid = Grid3::new(b);
    let mut segs = Vec::new();
    let mut seen: Vec<u32> = vec![u32::MAX; b.len()];
    for (ka, ta) in a.iter().enumerate() {
        let Some(pa) = plane(ta) else { continue };
        let (lo, hi) = bbox(ta);
        let (i0, i1) = (grid.idx(lo), grid.idx(hi));
        for i in i0.0..=i1.0 {
            for j in i0.1..=i1.1 {
                for l in i0.2..=i1.2 {
                    let Some(list) = grid.cells.get(&(i, j, l)) else { continue };
                    for &kb in list {
                        if seen[kb as usize] == ka as u32 {
                            continue;
                        }
                        seen[kb as usize] = ka as u32;
                        let tb = &b[kb as usize];
                        let (blo, bhi) = bbox(tb);
                        if blo.x > hi.x || bhi.x < lo.x || blo.y > hi.y || bhi.y < lo.y || blo.z > hi.z || bhi.z < lo.z {
                            continue;
                        }
                        let Some(pbk) = &pb[kb as usize] else { continue };
                        if let Some(s) = tri_tri(ta, &pa, tb, pbk, tol) {
                            segs.push(s);
                        }
                    }
                }
            }
        }
    }
    let r = chain(&segs, 1e-6 * scale);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 24 {
            c.clear();
        }
        c.insert(key, r.clone());
    });
    r
}

type Key = (u64, u64, u64);
fn key(p: V3) -> Key {
    (p.x.to_bits(), p.y.to_bits(), p.z.to_bits())
}

/// Склейка отрезков в ломаные: сначала по точно совпадающим концам, затем
/// оставшиеся разрывы — по близости концов (`tol`).
pub fn chain(segs: &[(V3, V3)], tol: f64) -> Polylines {
    let mut adj: HashMap<Key, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        if key(*a) == key(*b) {
            continue;
        }
        adj.entry(key(*a)).or_default().push(i);
        adj.entry(key(*b)).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut lines: Vec<Vec<V3>> = Vec::new();
    let other = |i: usize, p: V3| if key(segs[i].0) == key(p) { segs[i].1 } else { segs[i].0 };
    for s in 0..segs.len() {
        if used[s] || key(segs[s].0) == key(segs[s].1) {
            continue;
        }
        used[s] = true;
        let mut line = vec![segs[s].0, segs[s].1];
        // вперёд, затем назад
        for dir in 0..2 {
            loop {
                let end = *line.last().unwrap();
                let next = adj.get(&key(end)).and_then(|v| v.iter().copied().find(|&i| !used[i]));
                let Some(i) = next else { break };
                used[i] = true;
                line.push(other(i, end));
            }
            if dir == 0 {
                line.reverse();
            }
        }
        lines.push(line);
    }
    // склейка по близости
    let close = |a: V3, b: V3| (a - b).len() <= tol;
    let mut changed = true;
    while changed {
        changed = false;
        'outer: for i in 0..lines.len() {
            for j in 0..lines.len() {
                if i == j {
                    continue;
                }
                let (fi, li) = (lines[i][0], *lines[i].last().unwrap());
                let (fj, lj) = (lines[j][0], *lines[j].last().unwrap());
                let mut lj_v = None;
                if close(li, fj) {
                    lj_v = Some(lines[j][1..].to_vec());
                } else if close(li, lj) {
                    let mut v = lines[j].clone();
                    v.reverse();
                    lj_v = Some(v[1..].to_vec());
                } else if close(fi, lj) {
                    let mut v = lines[j].clone();
                    v.extend_from_slice(&lines[i][1..]);
                    lines[i] = v;
                } else if close(fi, fj) {
                    let mut v = lines[j].clone();
                    v.reverse();
                    v.extend_from_slice(&lines[i][1..]);
                    lines[i] = v;
                } else {
                    continue;
                }
                if let Some(v) = lj_v {
                    lines[i].extend(v);
                }
                lines.remove(j);
                changed = true;
                break 'outer;
            }
        }
    }
    lines
        .into_iter()
        .filter(|l| l.len() >= 2)
        .map(|mut l| {
            let closed = l.len() > 3 && close(l[0], *l.last().unwrap());
            if closed {
                l.pop();
            }
            (drop_collinear(l, closed), closed)
        })
        .collect()
}

/// Убрать промежуточные точки на прямых участках (сечение многогранника — многоугольник,
/// а не ломаная по диагоналям триангуляции граней).
fn drop_collinear(l: Vec<V3>, closed: bool) -> Vec<V3> {
    let n = l.len();
    if n < 3 {
        return l;
    }
    let straight = |a: V3, b: V3, c: V3| {
        let (u, v) = (b - a, c - b);
        u.cross(v).len() <= 1e-9 * u.len() * v.len() && u.dot(v) > 0.0
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let first_or_last = !closed && (i == 0 || i == n - 1);
        if first_or_last || !straight(l[(i + n - 1) % n], l[i], l[(i + 1) % n]) {
            out.push(l[i]);
        }
    }
    if out.len() < 2 { l } else { out }
}

/// Длина ломаной.
pub fn poly_len(p: &[V3], closed: bool) -> f64 {
    let mut s: f64 = p.windows(2).map(|w| (w[1] - w[0]).len()).sum();
    if closed && p.len() > 2 {
        s += (p[0] - p[p.len() - 1]).len();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surfaces as sf;

    #[test]
    fn sphere_section_is_circle() {
        let sg = sf::sphere(V3::new(0.0, 0.0, 0.0), 30.0);
        let tris = surf_tris(&sg);
        let r = slice(&tris, Plane3::from_point_normal(V3::new(0.0, 0.0, 10.0), V3::new(0.3, 0.1, 1.0)).unwrap());
        assert_eq!(r.len(), 1, "{}", r.len());
        assert!(r[0].1, "замкнута");
        // радиус сечения: √(R² − d²)
        let d = 10.0 / V3::new(0.3, 0.1, 1.0).len();
        let rr = (900.0 - d * d).sqrt();
        let len = poly_len(&r[0].0, true);
        assert!((len - std::f64::consts::TAU * rr).abs() < 0.02 * len, "{len} vs {}", std::f64::consts::TAU * rr);
        // мимо
        assert!(slice(&tris, Plane3 { n: V3::Z, d: 40.0 }).is_empty());
    }

    #[test]
    fn line_through_sphere_two_points() {
        let sg = sf::sphere(V3::new(0.0, 0.0, 0.0), 30.0);
        let tris = surf_tris(&sg);
        let ts = line_hits(&tris, V3::new(-50.0, 3.0, 2.0), V3::X);
        assert_eq!(ts.len(), 2, "{ts:?}");
        assert!((ts[0] - (50.0 - 29.8)).abs() < 1.0 && (ts[1] - (50.0 + 29.8)).abs() < 1.0, "{ts:?}");
        assert!(line_hits(&tris, V3::new(-50.0, 40.0, 0.0), V3::X).is_empty());
    }

    #[test]
    fn two_cylinders_intersect() {
        // вертикальный и горизонтальный цилиндры одного радиуса — две замкнутые кривые (эллипсы)
        let c1 = sf::cylinder(&sf::circle(V3::new(0.0, 0.0, -40.0), V3::Z, 20.0, 48), true, V3::new(0.0, 0.0, 80.0));
        let c2 = sf::cylinder(&sf::circle(V3::new(-40.0, 0.0, 0.0), V3::X, 15.0, 48), true, V3::new(80.0, 0.0, 0.0));
        let r = mesh_mesh(&surf_tris(&c1), &surf_tris(&c2));
        assert_eq!(r.len(), 2, "{:?}", r.iter().map(|x| (x.0.len(), x.1)).collect::<Vec<_>>());
        assert!(r.iter().all(|x| x.1));
        // точки кривых лежат на обоих цилиндрах
        for (l, _) in &r {
            for p in l {
                assert!((p.x.hypot(p.y) - 20.0).abs() < 0.5 && (p.y.hypot(p.z) - 15.0).abs() < 0.5, "{p:?}");
            }
        }
    }
}
