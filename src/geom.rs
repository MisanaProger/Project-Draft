//! Минимальная 3D-математика: векторы, прямые, плоскости, отсечение.

use serde::{Deserialize, Serialize};
use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl V3 {
    pub const ZERO: V3 = V3::new(0.0, 0.0, 0.0);
    pub const X: V3 = V3::new(1.0, 0.0, 0.0);
    pub const Y: V3 = V3::new(0.0, 1.0, 0.0);
    pub const Z: V3 = V3::new(0.0, 0.0, 1.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        V3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn normalized(self) -> V3 {
        let l = self.len();
        if l > 0.0 { self / l } else { self }
    }
    pub fn get(self, i: usize) -> f64 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }
    pub fn min(self, o: V3) -> V3 {
        V3::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    pub fn max(self, o: V3) -> V3 {
        V3::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    /// Какой-нибудь единичный вектор, перпендикулярный данному.
    pub fn any_perp(self) -> V3 {
        let a = if self.x.abs() < 0.9 { V3::X } else { V3::Y };
        self.cross(a).normalized()
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        V3::new(self.x * k, self.y * k, self.z * k)
    }
}
impl Div<f64> for V3 {
    type Output = V3;
    fn div(self, k: f64) -> V3 {
        V3::new(self.x / k, self.y / k, self.z / k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        V3::new(-self.x, -self.y, -self.z)
    }
}

/// Плоскость проекций эпюра: H = П₁ (x, y), V = П₂ (x, z), W = П₃ (y, z).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Proj {
    #[default]
    H,
    V,
    W,
}

impl Proj {
    /// Координаты проекции точки в поле: (u, v). На эпюре u — по горизонтали
    /// (для П₁, П₂ — x, для П₃ — y), v — по вертикали (y, z, z).
    pub fn uv(self, p: V3) -> (f64, f64) {
        match self {
            Proj::H => (p.x, p.y),
            Proj::V => (p.x, p.z),
            Proj::W => (p.y, p.z),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Proj::H => "П₁",
            Proj::V => "П₂",
            Proj::W => "П₃",
        }
    }
    /// Нижний индекс проекции (1, 2, 3).
    pub fn index(self) -> u8 {
        match self {
            Proj::H => 1,
            Proj::V => 2,
            Proj::W => 3,
        }
    }
}

/// Прямая: точка + направляющий вектор.
#[derive(Clone, Copy, Debug)]
pub struct Line3 {
    pub p: V3,
    pub d: V3,
}

/// Плоскость: n·X = d (n — единичный вектор).
#[derive(Clone, Copy, Debug)]
pub struct Plane3 {
    pub n: V3,
    pub d: f64,
}

pub const EPS: f64 = 1e-9;

impl Plane3 {
    pub fn from_point_normal(p: V3, n: V3) -> Option<Plane3> {
        let l = n.len();
        if l < EPS {
            return None;
        }
        let n = n / l;
        Some(Plane3 { n, d: n.dot(p) })
    }
    pub fn from_points(a: V3, b: V3, c: V3) -> Option<Plane3> {
        Self::from_point_normal(a, (b - a).cross(c - a))
    }
    pub fn signed_dist(&self, p: V3) -> f64 {
        self.n.dot(p) - self.d
    }
}

/// Результат пересечения двух прямых.
pub enum LineLineResult {
    Point(V3),
    Parallel,
    Skew(f64),
}

pub fn intersect_lines(a: Line3, b: Line3, tol: f64) -> LineLineResult {
    let w0 = a.p - b.p;
    let aa = a.d.dot(a.d);
    let bb = b.d.dot(b.d);
    let ab = a.d.dot(b.d);
    let ad = a.d.dot(w0);
    let bd = b.d.dot(w0);
    let den = aa * bb - ab * ab;
    if den.abs() < EPS * aa * bb {
        return LineLineResult::Parallel;
    }
    let s = (ab * bd - bb * ad) / den;
    let t = (aa * bd - ab * ad) / den;
    let pa = a.p + a.d * s;
    let pb = b.p + b.d * t;
    let dist = (pa - pb).len();
    if dist > tol {
        LineLineResult::Skew(dist)
    } else {
        LineLineResult::Point((pa + pb) * 0.5)
    }
}

pub fn intersect_line_plane(l: Line3, pl: Plane3) -> Option<V3> {
    let den = pl.n.dot(l.d);
    if den.abs() < EPS * l.d.len() {
        return None;
    }
    let t = (pl.d - pl.n.dot(l.p)) / den;
    Some(l.p + l.d * t)
}

pub fn intersect_planes(a: Plane3, b: Plane3) -> Option<Line3> {
    let d = a.n.cross(b.n);
    let dd = d.dot(d);
    if dd < 1e-12 {
        return None;
    }
    // точка: (d1 (n2×d) + d2 (d×n1)) / |d|^2
    let p = (b.n.cross(d) * a.d + d.cross(a.n) * b.d) / dd;
    Some(Line3 { p, d: d.normalized() })
}

/// Ось-ориентированный параллелепипед.
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: V3,
    pub max: V3,
}

impl Aabb {
    pub fn corners(&self) -> [V3; 8] {
        let (a, b) = (self.min, self.max);
        [
            V3::new(a.x, a.y, a.z),
            V3::new(b.x, a.y, a.z),
            V3::new(b.x, b.y, a.z),
            V3::new(a.x, b.y, a.z),
            V3::new(a.x, a.y, b.z),
            V3::new(b.x, a.y, b.z),
            V3::new(b.x, b.y, b.z),
            V3::new(a.x, b.y, b.z),
        ]
    }

    /// Отсечение прямой p + t d параллелепипедом (метод слоёв).
    pub fn clip_line(&self, l: Line3) -> Option<(V3, V3)> {
        let mut t0 = f64::NEG_INFINITY;
        let mut t1 = f64::INFINITY;
        for i in 0..3 {
            let p = l.p.get(i);
            let d = l.d.get(i);
            let (lo, hi) = (self.min.get(i), self.max.get(i));
            if d.abs() < 1e-12 {
                if p < lo - 1e-7 || p > hi + 1e-7 {
                    return None;
                }
            } else {
                let mut a = (lo - p) / d;
                let mut b = (hi - p) / d;
                if a > b {
                    std::mem::swap(&mut a, &mut b);
                }
                t0 = t0.max(a);
                t1 = t1.min(b);
            }
        }
        if t0 > t1 || !t0.is_finite() || !t1.is_finite() {
            return None;
        }
        Some((l.p + l.d * t0, l.p + l.d * t1))
    }

    /// Многоугольник сечения параллелепипеда плоскостью (упорядоченный по обходу).
    pub fn clip_plane(&self, pl: Plane3) -> Vec<V3> {
        const EDGES: [(usize, usize); 12] = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        let c = self.corners();
        let mut pts: Vec<V3> = Vec::new();
        for (i, j) in EDGES {
            let (a, b) = (c[i], c[j]);
            let da = pl.signed_dist(a);
            let db = pl.signed_dist(b);
            if (da <= 0.0 && db >= 0.0) || (da >= 0.0 && db <= 0.0) {
                let p = if (da - db).abs() < 1e-12 {
                    a
                } else {
                    a + (b - a) * (da / (da - db))
                };
                if !pts.iter().any(|q| (*q - p).len() < 1e-7) {
                    pts.push(p);
                }
            }
        }
        if pts.len() < 3 {
            return Vec::new();
        }
        let center = pts.iter().fold(V3::ZERO, |s, p| s + *p) / pts.len() as f64;
        let u = pl.n.any_perp();
        let v = pl.n.cross(u);
        pts.sort_by(|a, b| {
            let fa = (*a - center).dot(v).atan2((*a - center).dot(u));
            let fb = (*b - center).dot(v).atan2((*b - center).dot(u));
            fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal)
        });
        pts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_line() {
        let a = Line3 { p: V3::ZERO, d: V3::X };
        let b = Line3 { p: V3::new(5.0, -3.0, 0.0), d: V3::Y };
        match intersect_lines(a, b, 1e-6) {
            LineLineResult::Point(p) => assert!((p - V3::new(5.0, 0.0, 0.0)).len() < 1e-9),
            _ => panic!(),
        }
        let c = Line3 { p: V3::new(5.0, -3.0, 1.0), d: V3::Y };
        assert!(matches!(intersect_lines(a, c, 1e-6), LineLineResult::Skew(_)));
    }

    #[test]
    fn planes() {
        let h = Plane3::from_point_normal(V3::new(0.0, 0.0, 10.0), V3::Z).unwrap();
        let f = Plane3::from_point_normal(V3::new(0.0, 20.0, 0.0), V3::Y).unwrap();
        let l = intersect_planes(h, f).unwrap();
        assert!(h.signed_dist(l.p).abs() < 1e-9 && f.signed_dist(l.p).abs() < 1e-9);
        let poly = Aabb { min: V3::ZERO, max: V3::new(100.0, 100.0, 100.0) }.clip_plane(h);
        assert_eq!(poly.len(), 4);
    }
}
