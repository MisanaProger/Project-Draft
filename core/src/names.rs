//! Обозначения (штрихи и индексы проекций) и рабочий объём сцены.

use crate::geom::{Aabb, V3};
use crate::scene::{Geo, Id};
use std::collections::HashMap;

/// Нижний индекс цифры: 1 → «₁».
pub fn subscript(n: u8) -> char {
    ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'][(n % 10) as usize]
}

/// Штрихи проекции по номеру плоскости: π₁ → ′, π₂ → ″, π₃ → ‴,
/// дополнительные π₄, π₅… → римские цифры (Aᴵⱽ, Aⱽ…).
pub fn prime(idx: u8) -> &'static str {
    match idx {
        0 => "₀",
        1 => "′",
        2 => "″",
        3 => "‴",
        4 => "ᴵⱽ",
        5 => "ⱽ",
        6 => "ⱽᴵ",
        7 => "ⱽᴵᴵ",
        8 => "ⱽᴵᴵᴵ",
        _ => "*",
    }
}

/// Обозначение проекции объекта: A → A′ (π₁), A″ (π₂), A‴ (π₃);
/// имя из нескольких заглавных букв — штрих у каждой: AB → A′B′.
pub fn sub(name: &str, idx: u8) -> String {
    let s = prime(idx);
    let caps = name.chars().count() > 1 && name.chars().all(|ch| ch.is_uppercase());
    if caps { name.chars().map(|ch| format!("{ch}{s}")).collect() } else { format!("{name}{s}") }
}

/// Рабочий объём сцены: в нём отсекаются бесконечные прямые и плоскости.
pub fn work_box(geo: &HashMap<Id, Geo>) -> Aabb {
    let mut lo = V3::ZERO;
    let mut hi = V3::ZERO;
    let mut any = false;
    let mut add = |p: V3| {
        if p.x.is_finite() && p.y.is_finite() && p.z.is_finite() {
            lo = lo.min(p);
            hi = hi.max(p);
            any = true;
        }
    };
    for g in geo.values() {
        match g {
            Geo::Point(p) => add(*p),
            Geo::Segment(a, b) => {
                add(*a);
                add(*b);
            }
            Geo::Plane(_, pts) => pts.iter().for_each(|p| add(*p)),
            Geo::Curve(pts, _) => pts.iter().for_each(|p| add(*p)),
            Geo::Poly(pg) => pg.verts.iter().for_each(|p| add(*p)),
            Geo::Curves(parts) => parts.iter().flat_map(|(pts, _)| pts).for_each(|p| add(*p)),
            Geo::Surface(sg) => sg.points().for_each(|p| add(*p)),
            _ => {}
        }
    }
    if !any {
        hi = V3::new(80.0, 60.0, 60.0);
    }
    let size = (hi - lo).len().max(40.0);
    let m = 0.15 * size + 10.0;
    let ax = |l: f64, h: f64| -> (f64, f64) {
        let lo = if l < 0.0 { l - m } else { 0.0 };
        (lo, h.max(0.0) + m)
    };
    let (x0, x1) = ax(lo.x, hi.x);
    let (y0, y1) = ax(lo.y, hi.y);
    let (z0, z1) = ax(lo.z, hi.z);
    Aabb { min: V3::new(x0, y0, z0), max: V3::new(x1, y1, z1) }
}
