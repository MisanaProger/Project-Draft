//! Экспорт эпюра в DXF (AutoCAD R12, ASCII).
//!
//! Эпюр берётся таким, как он нарисован: линии, ломаные, окружности (точки) и
//! подписи. Координаты — в единицах модели (мм) от начала координат O, ось Y
//! чертежа направлена вверх. Формат DWG закрыт, поэтому сохраняется DXF — его
//! открывают AutoCAD, nanoCAD, КОМПАС, LibreCAD и др. и могут сохранить в DWG.

use egui::{Color32, Pos2, Rect, Shape};
use std::fmt::Write;

/// Снимок нарисованного эпюра.
#[derive(Clone, Debug, Default)]
pub struct Capture {
    /// Начало координат O на экране и масштаб (пикселей на единицу).
    pub o: Pos2,
    pub s: f32,
    pub shapes: Vec<Shape>,
    /// Подписи: прямоугольник на экране, текст, цвет, размер шрифта (px).
    pub texts: Vec<(Rect, String, Color32, f32)>,
}

impl Capture {
    fn pt(&self, p: Pos2) -> (f64, f64) {
        (((p.x - self.o.x) / self.s) as f64, (-(p.y - self.o.y) / self.s) as f64)
    }
}

/// Цвет AutoCAD (ACI), ближайший к заданному. Тёмные и светлые серые — 7
/// (чёрный на светлом фоне, белый на тёмном).
pub fn aci(c: Color32) -> u8 {
    let (r, g, b) = (c.r() as f32, c.g() as f32, c.b() as f32);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max - min < 30.0 {
        return 7;
    }
    let mut best = (f32::MAX, 7u8);
    for i in 10u8..=249 {
        let (pr, pg, pb) = aci_rgb(i);
        let d = (pr - r).powi(2) + (pg - g).powi(2) + (pb - b).powi(2);
        if d < best.0 {
            best = (d, i);
        }
    }
    best.1
}

/// Приближённый RGB цвета ACI 10…249: тон шагами по 15°, яркость и насыщенность
/// по последней цифре номера.
fn aci_rgb(i: u8) -> (f32, f32, f32) {
    let h = ((i - 10) / 10) as f32 * 15.0;
    let k = (i - 10) % 10;
    let v = [255.0, 255.0, 165.0, 165.0, 127.0, 127.0, 76.0, 76.0, 38.0, 38.0][k as usize];
    let lo = if k.is_multiple_of(2) { 0.0 } else { v * 0.5 };
    let f = |n: f32| {
        let kk = (n + h / 60.0) % 6.0;
        let t = (kk.min(4.0 - kk)).clamp(0.0, 1.0);
        v - (v - lo) * t
    };
    (f(5.0), f(3.0), f(1.0))
}

/// Текст для DXF: не-ASCII знаки — как \U+XXXX (кириллица, штрихи, π, индексы).
fn dxf_text(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii() && !ch.is_ascii_control() {
            out.push(ch);
        } else if (ch as u32) <= 0xFFFF {
            let _ = write!(out, "\\U+{:04X}", ch as u32);
        }
    }
    out
}

fn visible(c: Color32) -> bool {
    c.a() >= 200
}

struct Writer {
    out: String,
}

impl Writer {
    fn pair(&mut self, code: i32, v: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{code}\n{v}");
    }
    fn num(&mut self, code: i32, v: f64) {
        self.pair(code, format!("{v:.4}"));
    }
    fn head(&mut self, kind: &str, layer: &str, color: Color32) {
        self.pair(0, kind);
        self.pair(8, layer);
        self.pair(62, aci(color));
    }
    fn line(&mut self, a: (f64, f64), b: (f64, f64), color: Color32) {
        self.head("LINE", "EPURE", color);
        self.num(10, a.0);
        self.num(20, a.1);
        self.num(11, b.0);
        self.num(21, b.1);
    }
    fn polyline(&mut self, pts: &[(f64, f64)], closed: bool, color: Color32) {
        self.head("POLYLINE", "EPURE", color);
        self.pair(66, 1);
        self.num(10, 0.0);
        self.num(20, 0.0);
        self.pair(70, if closed { 1 } else { 0 });
        for p in pts {
            self.pair(0, "VERTEX");
            self.pair(8, "EPURE");
            self.num(10, p.0);
            self.num(20, p.1);
        }
        self.pair(0, "SEQEND");
        self.pair(8, "EPURE");
    }
}

fn shape(w: &mut Writer, c: &Capture, sh: &Shape) {
    match sh {
        Shape::Vec(v) => {
            for s in v {
                shape(w, c, s);
            }
        }
        Shape::LineSegment { points, stroke } if visible(stroke.color) => {
            w.line(c.pt(points[0]), c.pt(points[1]), stroke.color);
        }
        Shape::Path(p) => {
            let col = match p.stroke.color {
                egui::epaint::ColorMode::Solid(col) => col,
                _ => return,
            };
            if !visible(col) || p.stroke.width <= 0.0 || p.points.len() < 2 {
                return;
            }
            let pts: Vec<(f64, f64)> = p.points.iter().map(|q| c.pt(*q)).collect();
            if pts.len() == 2 {
                w.line(pts[0], pts[1], col);
            } else {
                w.polyline(&pts, p.closed, col);
            }
        }
        Shape::Circle(cs) => {
            let col = if visible(cs.fill) {
                cs.fill
            } else if visible(cs.stroke.color) && cs.stroke.width > 0.0 {
                cs.stroke.color
            } else {
                return;
            };
            let p = c.pt(cs.center);
            w.head("CIRCLE", "POINTS", col);
            w.num(10, p.0);
            w.num(20, p.1);
            w.num(40, (cs.radius / c.s) as f64);
        }
        _ => {}
    }
}

/// Текст файла DXF.
pub fn to_dxf(c: &Capture) -> String {
    let mut w = Writer { out: String::new() };
    w.pair(0, "SECTION");
    w.pair(2, "HEADER");
    w.pair(9, "$ACADVER");
    w.pair(1, "AC1009");
    w.pair(0, "ENDSEC");
    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    for sh in &c.shapes {
        shape(&mut w, c, sh);
    }
    for (r, t, col, size) in &c.texts {
        // базовая линия — немного выше нижнего края прямоугольника подписи
        let h = (size * 0.68 / c.s) as f64;
        let p = c.pt(Pos2::new(r.min.x + 2.0, r.max.y - size * 0.22));
        w.head("TEXT", "LABELS", *col);
        w.num(10, p.0);
        w.num(20, p.1);
        w.num(40, h);
        w.pair(1, dxf_text(t));
    }
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Stroke, Vec2};

    #[test]
    fn dxf_entities() {
        let cap = Capture {
            o: Pos2::new(100.0, 100.0),
            s: 2.0,
            shapes: vec![
                Shape::line_segment([Pos2::new(100.0, 100.0), Pos2::new(120.0, 80.0)], Stroke::new(1.0, Color32::RED)),
                Shape::circle_filled(Pos2::new(110.0, 100.0), 4.0, Color32::from_rgb(30, 120, 220)),
                // полупрозрачная подсветка не экспортируется
                Shape::circle_filled(Pos2::new(0.0, 0.0), 7.0, Color32::from_rgba_unmultiplied(255, 170, 0, 100)),
                Shape::line(vec![Pos2::new(0.0, 0.0), Pos2::new(2.0, 0.0), Pos2::new(2.0, 2.0)], Stroke::new(1.0, Color32::BLACK)),
            ],
            texts: vec![(Rect::from_min_size(Pos2::new(100.0, 90.0), Vec2::new(20.0, 16.0)), "A′ π₁".into(), Color32::BLACK, 14.0)],
        };
        let d = to_dxf(&cap);
        assert_eq!(d.matches("\nLINE\n").count(), 1);
        assert_eq!(d.matches("\nCIRCLE\n").count(), 1);
        assert_eq!(d.matches("\nPOLYLINE\n").count(), 1);
        assert!(d.contains("11\n10.0000\n21\n10.0000\n"), "конец линии (20 px → 10 мм, ось Y вверх)");
        assert!(d.contains("A\\U+2032 \\U+03C0\\U+2081"));
        assert!(d.ends_with("0\nEOF\n"));
        assert_eq!(aci(Color32::RED), 10);
        assert_eq!(aci(Color32::from_gray(40)), 7);
    }
}
