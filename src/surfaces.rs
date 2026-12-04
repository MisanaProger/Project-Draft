//! Кривые и поверхности: дискретизация, построение сеток, очерки.
//!
//! Поверхность хранится как сетка точек `grid[i][j]`: индекс `i` идёт вдоль
//! направляющей (или по углу поворота), `j` — вдоль образующей. У линейчатых
//! поверхностей образующие (столбцы `i = const`) — прямые.

use crate::geom::*;

/// Число точек вдоль направляющей.
pub const NU: usize = 48;
/// Число точек вдоль образующей.
pub const NV: usize = 14;

#[derive(Clone, Debug)]
pub struct SurfGeo {
    pub grid: Vec<Vec<V3>>,
    /// Образующие — прямые.
    pub ruled: bool,
    /// Сетка замкнута по `i` (например, поверхность вращения).
    pub closed_u: bool,
}

/// Окружность с центром `c`, нормалью `n`, радиусом `r`.
pub fn circle(c: V3, n: V3, r: f64, count: usize) -> Vec<V3> {
    let n = n.normalized();
    let u = n.any_perp();
    let v = n.cross(u);
    (0..count)
        .map(|k| {
            let a = k as f64 / count as f64 * std::f64::consts::TAU;
            c + u * (r * a.cos()) + v * (r * a.sin())
        })
        .collect()
}

/// Окружность через три точки: (центр, нормаль, радиус).
pub fn circumcircle(a: V3, b: V3, c: V3) -> Option<(V3, V3, f64)> {
    let ab = b - a;
    let ac = c - a;
    let n = ab.cross(ac);
    let nn = n.dot(n);
    if nn < 1e-12 {
        return None;
    }
    let to = (n.cross(ab) * ac.dot(ac) + ac.cross(n) * ab.dot(ab)) / (2.0 * nn);
    let center = a + to;
    // направление обхода: от A к B
    Some((center, n.normalized(), to.len()))
}

/// Окружность через три точки, начинающаяся в A и идущая через B.
pub fn circle_3p(a: V3, b: V3, c: V3, count: usize) -> Option<Vec<V3>> {
    let (o, n, r) = circumcircle(a, b, c)?;
    let u = (a - o).normalized();
    let v = n.cross(u);
    Some(
        (0..count)
            .map(|k| {
                let t = k as f64 / count as f64 * std::f64::consts::TAU;
                o + u * (r * t.cos()) + v * (r * t.sin())
            })
            .collect(),
    )
}

/// Сплайн Кэтмелла–Рома через точки.
/// Кривая Безье по опорным точкам (алгоритм де Кастельжо), `n` отрезков.
pub fn bezier(ctrl: &[V3], n: usize) -> Vec<V3> {
    (0..=n)
        .map(|k| {
            let t = k as f64 / n as f64;
            let mut b = ctrl.to_vec();
            for r in 1..b.len() {
                for i in 0..b.len() - r {
                    b[i] = b[i] * (1.0 - t) + b[i + 1] * t;
                }
            }
            b[0]
        })
        .collect()
}

pub fn spline(pts: &[V3], closed: bool, per_seg: usize) -> Vec<V3> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let get = |i: isize| -> V3 {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            pts[0] * 2.0 - pts[1]
        } else if i as usize >= n {
            pts[n - 1] * 2.0 - pts[n - 2]
        } else {
            pts[i as usize]
        }
    };
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for s in 0..segs {
        let i = s as isize;
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..per_seg {
            let t = k as f64 / per_seg as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let p = (p1 * 2.0
                + (p2 - p0) * t
                + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2
                + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * t3)
                * 0.5;
            out.push(p);
        }
    }
    if !closed {
        out.push(pts[n - 1]);
    }
    out
}

/// Перевыборка ломаной по длине дуги в `count` точек.
/// Для замкнутой ломаной первая точка не повторяется в конце.
pub fn resample(poly: &[V3], closed: bool, count: usize) -> Vec<V3> {
    if poly.len() < 2 {
        return vec![poly.first().copied().unwrap_or_default(); count];
    }
    let mut pts = poly.to_vec();
    if closed {
        pts.push(poly[0]);
    }
    let mut acc = vec![0.0];
    for w in pts.windows(2) {
        acc.push(acc.last().unwrap() + (w[1] - w[0]).len());
    }
    let total = *acc.last().unwrap();
    if total < 1e-12 {
        return vec![pts[0]; count];
    }
    let denom = if closed { count } else { count - 1 } as f64;
    let mut out = Vec::with_capacity(count);
    let mut seg = 0;
    for k in 0..count {
        let s = total * k as f64 / denom;
        while seg + 1 < acc.len() - 1 && acc[seg + 1] < s {
            seg += 1;
        }
        let l = acc[seg + 1] - acc[seg];
        let t = if l > 0.0 { (s - acc[seg]) / l } else { 0.0 };
        out.push(pts[seg] + (pts[seg + 1] - pts[seg]) * t.clamp(0.0, 1.0));
    }
    out
}

/// Поворот точки `p` вокруг прямой `axis` на угол `a`.
pub fn rotate(p: V3, axis: Line3, a: f64) -> V3 {
    let k = axis.d.normalized();
    let v = p - axis.p;
    let (s, c) = a.sin_cos();
    let r = v * c + k.cross(v) * s + k * (k.dot(v) * (1.0 - c));
    axis.p + r
}

fn lin(n: usize) -> impl Iterator<Item = f64> {
    (0..n).map(move |j| j as f64 / (n - 1) as f64)
}

/// Линейчатая поверхность по двум направляющим (цилиндроид, косая плоскость…).
pub fn ruled(a: &[V3], b: &[V3], closed: bool) -> SurfGeo {
    let grid = a
        .iter()
        .zip(b)
        .map(|(p, q)| lin(NV).map(|t| *p + (*q - *p) * t).collect())
        .collect();
    SurfGeo { grid, ruled: true, closed_u: closed }
}

/// Цилиндрическая: направляющая + вектор образующей.
pub fn cylinder(dir: &[V3], closed: bool, d: V3) -> SurfGeo {
    let b: Vec<V3> = dir.iter().map(|p| *p + d).collect();
    ruled(dir, &b, closed)
}

/// Цилиндрическая от направляющей до плоскости вдоль направления `d`.
pub fn cylinder_to_plane(dir: &[V3], closed: bool, d: V3, pl: Plane3) -> Option<SurfGeo> {
    let den = pl.n.dot(d);
    if den.abs() < 1e-9 {
        return None;
    }
    let b: Vec<V3> = dir
        .iter()
        .map(|p| *p + d * ((pl.d - pl.n.dot(*p)) / den))
        .collect();
    Some(ruled(dir, &b, closed))
}

/// Коническая: направляющая + вершина.
pub fn cone(dir: &[V3], closed: bool, apex: V3) -> SurfGeo {
    let a = vec![apex; dir.len()];
    ruled(&a, dir, closed)
}

/// Поверхность вращения образующей `genr` вокруг оси.
pub fn revolution(genr: &[V3], axis: Line3, ruled_gen: bool) -> SurfGeo {
    let grid = (0..NU)
        .map(|i| {
            let a = i as f64 / NU as f64 * std::f64::consts::TAU;
            genr.iter().map(|p| rotate(*p, axis, a)).collect()
        })
        .collect();
    SurfGeo { grid, ruled: ruled_gen, closed_u: true }
}

pub fn sphere(c: V3, r: f64) -> SurfGeo {
    let grid = (0..NU)
        .map(|i| {
            let lon = i as f64 / NU as f64 * std::f64::consts::TAU;
            lin(NV * 2)
                .map(|t| {
                    let lat = (t - 0.5) * std::f64::consts::PI;
                    c + V3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()) * r
                })
                .collect()
        })
        .collect();
    SurfGeo { grid, ruled: false, closed_u: true }
}

pub fn torus(c: V3, n: V3, big: f64, small: f64) -> SurfGeo {
    let n = n.normalized();
    let u = n.any_perp();
    // образующая окружность в меридиональной плоскости (u, n)
    let genr: Vec<V3> = (0..=NV * 2)
        .map(|k| {
            let a = k as f64 / (NV * 2) as f64 * std::f64::consts::TAU;
            c + u * (big + small * a.cos()) + n * (small * a.sin())
        })
        .collect();
    revolution(&genr, Line3 { p: c, d: n }, false)
}

impl SurfGeo {
    pub fn nu(&self) -> usize {
        self.grid.len()
    }
    pub fn nv(&self) -> usize {
        self.grid.first().map_or(0, |r| r.len())
    }

    /// Ячейки сетки: пары индексов (i, i+1) с учётом замыкания.
    pub fn cells_u(&self) -> Vec<(usize, usize)> {
        let n = self.nu();
        let mut v: Vec<(usize, usize)> = (0..n.saturating_sub(1)).map(|i| (i, i + 1)).collect();
        if self.closed_u && n > 2 {
            v.push((n - 1, 0));
        }
        v
    }

    /// Нормали в узлах (центральные разности).
    pub fn normals(&self) -> Vec<Vec<V3>> {
        let (nu, nv) = (self.nu(), self.nv());
        let g = &self.grid;
        let mut out = vec![vec![V3::ZERO; nv]; nu];
        for i in 0..nu {
            let (ip, im) = if self.closed_u {
                ((i + 1) % nu, (i + nu - 1) % nu)
            } else {
                ((i + 1).min(nu - 1), i.saturating_sub(1))
            };
            for j in 0..nv {
                let (jp, jm) = ((j + 1).min(nv - 1), j.saturating_sub(1));
                let du = g[ip][j] - g[im][j];
                let dv = g[i][jp] - g[i][jm];
                let mut n = du.cross(dv);
                if n.len() < 1e-9 {
                    // вырожденный узел (вершина конуса, полюс): берём соседний
                    let jj = if j == 0 { 1.min(nv - 1) } else { j - 1 };
                    n = (g[ip][jj] - g[im][jj]).cross(dv);
                }
                out[i][j] = n.normalized();
            }
        }
        out
    }

    /// Очерк при проецировании вдоль `view`: отрезки на поверхности, где
    /// нормаль перпендикулярна направлению проецирования.
    pub fn silhouette(&self, view: V3, normals: &[Vec<V3>]) -> Vec<(V3, V3)> {
        let g = &self.grid;
        let nv = self.nv();
        let s = |i: usize, j: usize| normals[i][j].dot(view);
        let mut out = Vec::new();
        for (i0, i1) in self.cells_u() {
            for j in 0..nv.saturating_sub(1) {
                let corners = [(i0, j), (i1, j), (i1, j + 1), (i0, j + 1)];
                let mut pts = Vec::with_capacity(4);
                for e in 0..4 {
                    let (a, b) = (corners[e], corners[(e + 1) % 4]);
                    let (sa, sb) = (s(a.0, a.1), s(b.0, b.1));
                    if (sa < 0.0) != (sb < 0.0) {
                        let t = sa / (sa - sb);
                        let (pa, pb) = (g[a.0][a.1], g[b.0][b.1]);
                        pts.push(pa + (pb - pa) * t);
                    }
                }
                if pts.len() >= 2 {
                    out.push((pts[0], pts[1]));
                }
                if pts.len() == 4 {
                    out.push((pts[2], pts[3]));
                }
            }
        }
        out
    }

    /// Граничные линии (ограничивающие поверхность).
    pub fn boundaries(&self) -> Vec<Vec<V3>> {
        let (nu, nv) = (self.nu(), self.nv());
        let mut out = Vec::new();
        if nu == 0 || nv == 0 {
            return out;
        }
        for j in [0, nv - 1] {
            let mut row: Vec<V3> = (0..nu).map(|i| self.grid[i][j]).collect();
            if self.closed_u {
                row.push(self.grid[0][j]);
            }
            let len: f64 = row.windows(2).map(|w| (w[1] - w[0]).len()).sum();
            if len > 1e-6 {
                out.push(row);
            }
        }
        if !self.closed_u {
            for i in [0, nu - 1] {
                out.push(self.grid[i].clone());
            }
        }
        out
    }

    /// Некоторые образующие (для линейчатых) — для показа на чертеже.
    pub fn generators(&self, count: usize) -> Vec<(V3, V3)> {
        if !self.ruled {
            return vec![];
        }
        let nu = self.nu();
        let nv = self.nv();
        let step = (nu / count.max(1)).max(1);
        (0..nu)
            .step_by(step)
            .map(|i| (self.grid[i][0], self.grid[i][nv - 1]))
            .collect()
    }

    pub fn points(&self) -> impl Iterator<Item = &V3> {
        self.grid.iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circumcircle_works() {
        let (c, _, r) = circumcircle(
            V3::new(1.0, 0.0, 0.0),
            V3::new(0.0, 1.0, 0.0),
            V3::new(-1.0, 0.0, 0.0),
        )
        .unwrap();
        assert!(c.len() < 1e-9 && (r - 1.0).abs() < 1e-9);
    }

    #[test]
    fn sphere_outline_on_p2_is_circle() {
        let s = sphere(V3::new(10.0, 20.0, 30.0), 15.0);
        let n = s.normals();
        let sil = s.silhouette(V3::Y, &n);
        assert!(!sil.is_empty());
        for (a, _) in sil {
            let d = (a.x - 10.0).hypot(a.z - 30.0);
            assert!((d - 15.0).abs() < 0.5, "{d}");
        }
    }

    #[test]
    fn resample_counts() {
        let pts = vec![V3::ZERO, V3::new(10.0, 0.0, 0.0)];
        let r = resample(&pts, false, 11);
        assert_eq!(r.len(), 11);
        assert!((r[5].x - 5.0).abs() < 1e-9);
    }
}
