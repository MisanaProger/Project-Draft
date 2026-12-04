//! Общие для обоих видов настройки и вспомогательные функции.

use crate::geom::{Aabb, V3};
use crate::scene::{Geo, Id};
use egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Показывать профильную плоскость проекций П3.
    pub show_p3: bool,
    /// Линии связи на эпюре.
    pub show_links: bool,
    /// Следы плоскостей.
    pub show_traces: bool,
    /// Проекции объектов на плоскости П1/П2/П3 в 3D-виде.
    pub show_3d_projections: bool,
    /// Подписи.
    pub show_labels: bool,
    /// Сетка на эпюре.
    pub show_grid: bool,
    /// Шаг привязки при перетаскивании точек (0 — без привязки).
    pub snap: f64,
    /// Показывать невидимые участки линий в 3D пунктиром/бледно.
    pub show_hidden: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_p3: false,
            show_links: true,
            show_traces: true,
            show_3d_projections: true,
            show_labels: true,
            show_grid: false,
            snap: 1.0,
            show_hidden: true,
        }
    }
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
    Aabb {
        min: V3::new(x0, y0, z0),
        max: V3::new(x1, y1, z1),
    }
}

pub fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Нижний индекс: "A" + 1 → "A₁".
pub fn sub(name: &str, idx: u8) -> String {
    let s = match idx {
        0 => '₀',
        1 => '₁',
        2 => '₂',
        _ => '₃',
    };
    format!("{name}{s}")
}

pub const AXIS_COLOR: Color32 = Color32::from_rgb(40, 40, 40);
pub const LINK_COLOR: Color32 = Color32::from_rgb(120, 120, 120);
pub const SELECT_COLOR: Color32 = Color32::from_rgb(255, 170, 0);
pub const BG_COLOR: Color32 = Color32::from_rgb(252, 252, 248);
