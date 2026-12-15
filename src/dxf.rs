//! Экспорт эпюра в DXF (AutoCAD R12, ASCII).
//!
//! Эпюр берётся таким, как он нарисован: линии, ломаные, окружности (точки) и
//! подписи (буквы шрифта ГОСТ тип Б — залитыми треугольниками SOLID).
//! Координаты — в единицах модели (мм) от начала координат O, ось Y
//! чертежа направлена вверх. Формат DWG закрыт, поэтому сохраняется DXF — его
//! открывают AutoCAD, nanoCAD, КОМПАС, LibreCAD и др. и могут сохранить в DWG.

use crate::gost::CapText;
use egui::{Color32, Pos2, Shape};
use std::fmt::Write;

/// Снимок нарисованного эпюра (или листа).
#[derive(Clone, Debug, Default)]
pub struct Capture {
    /// Начало координат вывода на экране и масштаб (пикселей на мм вывода):
    /// для эпюра — точка O и единица модели, для листа — левый нижний угол листа и мм бумаги.
    pub o: Pos2,
    pub s: f32,
    /// Размер листа, мм (для эпюра без листа — None: страница по габариту).
    pub page: Option<(f64, f64)>,
    /// Сохранять цвета объектов в SVG/PDF.
    pub color: bool,
    pub shapes: Vec<Shape>,
    /// Подписи чертёжным шрифтом.
    pub texts: Vec<CapText>,
}

impl Capture {
    pub fn pt(&self, p: Pos2) -> (f64, f64) {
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
    fn line(&mut self, a: (f64, f64), b: (f64, f64), layer: &str, color: Color32) {
        self.head("LINE", layer, color);
        self.num(10, a.0);
        self.num(20, a.1);
        self.num(11, b.0);
        self.num(21, b.1);
    }
    fn polyline(&mut self, pts: &[(f64, f64)], layer: &str, color: Color32) {
        self.head("POLYLINE", layer, color);
        self.pair(66, 1);
        self.num(10, 0.0);
        self.num(20, 0.0);
        self.pair(70, 0);
        for p in pts {
            self.pair(0, "VERTEX");
            self.pair(8, layer);
            self.num(10, p.0);
            self.num(20, p.1);
        }
        self.pair(0, "SEQEND");
        self.pair(8, layer);
    }
    /// Таблицы типов линий (ГОСТ 2.303) и слоёв.
    fn tables(&mut self) {
        self.pair(0, "SECTION");
        self.pair(2, "TABLES");
        let ltypes: [(&str, &str, &[f64]); 4] = [
            ("CONTINUOUS", "Solid line", &[]),
            ("DASHED", "__ __ __", &[4.0, -1.5]),
            ("CENTER", "____ . ____ .", &[12.0, -2.0, 0.0, -2.0]),
            ("PHANTOM", "____ . . ____", &[12.0, -2.0, 0.0, -1.5, 0.0, -2.0]),
        ];
        self.pair(0, "TABLE");
        self.pair(2, "LTYPE");
        self.pair(70, ltypes.len());
        for (name, descr, pat) in ltypes {
            self.pair(0, "LTYPE");
            self.pair(2, name);
            self.pair(70, 0);
            self.pair(3, descr);
            self.pair(72, 65);
            self.pair(73, pat.len());
            self.num(40, pat.iter().map(|x| x.abs()).sum::<f64>() + 0.0);
            for x in pat {
                self.num(49, *x);
            }
        }
        self.pair(0, "ENDTAB");
        let layers = [
            ("MAIN", "CONTINUOUS"),
            ("THIN", "CONTINUOUS"),
            ("HIDDEN", "DASHED"),
            ("LINKS", "CONTINUOUS"),
            ("BUILD", "CONTINUOUS"),
            ("CENTER", "CENTER"),
            ("PHANTOM", "PHANTOM"),
            ("POINTS", "CONTINUOUS"),
            ("TEXT", "CONTINUOUS"),
        ];
        self.pair(0, "TABLE");
        self.pair(2, "LAYER");
        self.pair(70, layers.len());
        for (name, lt) in layers {
            self.pair(0, "LAYER");
            self.pair(2, name);
            self.pair(70, 0);
            self.pair(62, 7);
            self.pair(6, lt);
        }
        self.pair(0, "ENDTAB");
        self.pair(0, "ENDSEC");
    }
}

/// Текст файла DXF: линии разложены по слоям по типам линий ГОСТ 2.303
/// (MAIN — основные, THIN — тонкие, HIDDEN — штриховые, CENTER — осевые,
/// PHANTOM — линии сгиба, LINKS — линии связи, BUILD — построения).
pub fn to_dxf(c: &Capture) -> String {
    use crate::export::Prim;
    let mut w = Writer { out: String::new() };
    w.pair(0, "SECTION");
    w.pair(2, "HEADER");
    w.pair(9, "$ACADVER");
    w.pair(1, "AC1009");
    w.pair(9, "$LTSCALE");
    w.num(40, 1.0);
    w.pair(0, "ENDSEC");
    w.tables();
    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    for p in crate::export::prims(c) {
        match p {
            Prim::Line { pts, ln, color } => {
                if pts.len() == 2 {
                    w.line(pts[0], pts[1], ln.layer(), color);
                } else if pts.len() > 2 {
                    w.polyline(&pts, ln.layer(), color);
                }
            }
            Prim::Dot { c: q, r, color, .. } => {
                w.head("CIRCLE", "POINTS", color);
                w.num(10, q.0);
                w.num(20, q.1);
                w.num(40, r);
            }
            Prim::Text { pos, h, text, color, angle } => {
                // буквы шрифта ГОСТ тип Б — залитыми треугольниками (SOLID): так они
                // выглядят одинаково в любой CAD-программе, без шрифтов в системе
                w.pair(999, format!("text: {}", dxf_text(&text)));
                for t in crate::export::text_tris(pos, h, &text, angle) {
                    w.head("SOLID", "TEXT", color);
                    // у SOLID третья и четвёртая вершины идут «крест-накрест»; у треугольника они совпадают
                    for (k, q) in [t[0], t[1], t[2], t[2]].into_iter().enumerate() {
                        w.pair(10 + k as i32, format!("{:.3}", q.0));
                        w.pair(20 + k as i32, format!("{:.3}", q.1));
                    }
                }
            }
        }
    }
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Stroke;

    #[test]
    fn dxf_entities() {
        let cap = Capture {
            o: Pos2::new(100.0, 100.0),
            s: 2.0,
            page: None,
            color: true,
            shapes: vec![
                Shape::line_segment([Pos2::new(100.0, 100.0), Pos2::new(120.0, 80.0)], Stroke::new(1.0, Color32::RED)),
                Shape::circle_filled(Pos2::new(110.0, 100.0), 4.0, Color32::from_rgb(30, 120, 220)),
                // полупрозрачная подсветка не экспортируется
                Shape::circle_filled(Pos2::new(0.0, 0.0), 7.0, Color32::from_rgba_unmultiplied(255, 170, 0, 100)),
                Shape::line(vec![Pos2::new(0.0, 0.0), Pos2::new(2.0, 0.0), Pos2::new(2.0, 2.0)], Stroke::new(1.0, Color32::BLACK)),
                crate::gost::tagged(
                    crate::gost::Ln::Hidden,
                    vec![Pos2::new(0.0, 0.0), Pos2::new(4.0, 0.0)],
                    Stroke::new(1.0, Color32::BLACK),
                ),
            ],
            texts: vec![crate::gost::CapText {
                pos: Pos2::new(102.0, 96.0),
                h: 9.0,
                text: "A′ π₁".into(),
                color: Color32::BLACK,
                angle: 0.0,
            }],
        };
        let d = to_dxf(&cap);
        assert_eq!(d.matches("\nLINE\n").count(), 2);
        assert!(d.contains("LINE\n8\nHIDDEN\n"), "невидимая линия — в слое HIDDEN");
        assert!(d.contains("2\nDASHED\n"));
        assert_eq!(d.matches("\nCIRCLE\n").count(), 1);
        assert_eq!(d.matches("\nPOLYLINE\n").count(), 1);
        assert!(d.contains("11\n10.0000\n21\n10.0000\n"), "конец линии (20 px → 10 мм, ось Y вверх)");
        assert!(d.contains("A\\U+2032 \\U+03C0\\U+2081"), "текст подписи — в комментарии");
        assert!(d.matches("\nSOLID\n8\nTEXT\n").count() > 20, "буквы — залитыми треугольниками в слое TEXT");
        assert!(!d.contains("\nTEXT\n8\n"), "без объектов TEXT: шрифт CAD-программы не подменяет ГОСТ тип Б");
        assert!(d.ends_with("0\nEOF\n"));
        assert_eq!(aci(Color32::RED), 10);
        assert_eq!(aci(Color32::from_gray(40)), 7);
    }
}
