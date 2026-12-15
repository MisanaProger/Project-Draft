//! Экспорт чертежа в SVG и PDF (векторно, в миллиметрах).
//!
//! Снимок нарисованного эпюра (или листа) переводится в примитивы: ломаные с
//! типом линии по ГОСТ 2.303, точки и подписи. Подписи выводятся линиями
//! чертёжного шрифта, поэтому файлы не зависят от установленных шрифтов.

use crate::dxf::Capture;
use crate::gost::{Ln, S_MAIN, class_of, is_grayish, path_color, tag_of};
use egui::{Color32, Shape};
use std::fmt::Write;

/// Примитив чертежа в мм (ось y вверх).
#[derive(Clone, Debug)]
pub enum Prim {
    Line {
        pts: Vec<(f64, f64)>,
        ln: Ln,
        color: Color32,
    },
    Dot {
        c: (f64, f64),
        r: f64,
        color: Color32,
        fill: bool,
    },
    /// `angle` — поворот строки против часовой стрелки (радианы).
    Text {
        pos: (f64, f64),
        h: f64,
        text: String,
        color: Color32,
        angle: f64,
    },
}

fn solid(c: Color32) -> bool {
    c.a() >= 200
}

fn collect(c: &Capture, sh: &Shape, out: &mut Vec<Prim>) {
    if let Some((ln, p)) = tag_of(sh) {
        if let Some(col) = path_color(p).filter(|x| solid(*x)) {
            let mut pts: Vec<(f64, f64)> = p.points.iter().map(|q| c.pt(*q)).collect();
            if p.closed && !pts.is_empty() {
                pts.push(pts[0]);
            }
            out.push(Prim::Line { pts, ln, color: col });
        }
        return;
    }
    match sh {
        Shape::Vec(v) => {
            for s in v {
                collect(c, s, out);
            }
        }
        Shape::LineSegment { points, stroke } if solid(stroke.color) && stroke.width > 0.0 => {
            out.push(Prim::Line { pts: vec![c.pt(points[0]), c.pt(points[1])], ln: class_of(stroke.width), color: stroke.color });
        }
        Shape::Path(p) => {
            let Some(col) = path_color(p).filter(|x| solid(*x)) else { return };
            if p.stroke.width <= 0.0 || p.points.len() < 2 {
                return;
            }
            let mut pts: Vec<(f64, f64)> = p.points.iter().map(|q| c.pt(*q)).collect();
            if p.closed {
                pts.push(pts[0]);
            }
            out.push(Prim::Line { pts, ln: class_of(p.stroke.width), color: col });
        }
        Shape::Circle(cs) => {
            if solid(cs.fill) {
                out.push(Prim::Dot { c: c.pt(cs.center), r: 0.5, color: cs.fill, fill: true });
            } else if solid(cs.stroke.color) && cs.stroke.width > 0.0 {
                out.push(Prim::Dot { c: c.pt(cs.center), r: 1.0, color: cs.stroke.color, fill: false });
            }
        }
        _ => {}
    }
}

/// Примитивы снимка.
pub fn prims(c: &Capture) -> Vec<Prim> {
    let mut out = Vec::new();
    for sh in &c.shapes {
        collect(c, sh, &mut out);
    }
    for t in &c.texts {
        out.push(Prim::Text { pos: c.pt(t.pos), h: (t.h / c.s) as f64, text: t.text.clone(), color: t.color, angle: t.angle as f64 });
    }
    out
}

/// Контуры букв подписи в мм (ось y вверх), строка повёрнута на `angle` против
/// часовой стрелки. Контуры замкнуты; заливка — по правилу ненулевого обхода.
pub fn text_polys(pos: (f64, f64), h: f64, text: &str, angle: f64) -> Vec<Vec<(f64, f64)>> {
    let (sn, cs) = angle.sin_cos();
    crate::gostfont::outlines(text, h as f32)
        .into_iter()
        .map(|s| {
            s.iter()
                .map(|p| {
                    let (x, y) = (p[0] as f64, p[1] as f64);
                    (pos.0 + x * cs - y * sn, pos.1 + x * sn + y * cs)
                })
                .collect()
        })
        .collect()
}

/// Треугольники заливки букв подписи в мм (ось y вверх), как у `text_polys`.
pub fn text_tris(pos: (f64, f64), h: f64, text: &str, angle: f64) -> Vec<[(f64, f64); 3]> {
    let (sn, cs) = angle.sin_cos();
    let at = |x: f32, y: f32| {
        let (x, y) = (x as f64 * h, y as f64 * h);
        (pos.0 + x * cs - y * sn, pos.1 + x * sn + y * cs)
    };
    let mut out = Vec::new();
    for (dx, g) in crate::gostfont::layout(text) {
        for t in g.tris.chunks_exact(3) {
            let v = |i: u32| {
                let p = g.verts[i as usize];
                at(dx + p[0], p[1])
            };
            out.push([v(t[0]), v(t[1]), v(t[2])]);
        }
    }
    out
}

/// Страница: размер (мм) и сдвиг примитивов на неё.
struct Page {
    w: f64,
    h: f64,
    dx: f64,
    dy: f64,
}

fn page(c: &Capture, prims: &[Prim]) -> Page {
    if let Some((w, h)) = c.page {
        return Page { w, h, dx: 0.0, dy: 0.0 };
    }
    let (mut lo, mut hi) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
    let mut add = |p: (f64, f64)| {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    };
    for p in prims {
        match p {
            Prim::Line { pts, .. } => pts.iter().for_each(|q| add(*q)),
            Prim::Dot { c, r, .. } => {
                add((c.0 - r, c.1 - r));
                add((c.0 + r, c.1 + r));
            }
            Prim::Text { pos, h, text, angle, .. } => {
                let (sn, cs) = angle.sin_cos();
                let w = crate::gostfont::width(text, *h as f32) as f64 + h * 0.3;
                for (x, y) in [(0.0, -h * 0.3), (w, -h * 0.3), (0.0, h * 1.2), (w, h * 1.2)] {
                    add((pos.0 + x * cs - y * sn, pos.1 + x * sn + y * cs));
                }
            }
        }
    }
    if lo.0 > hi.0 {
        return Page { w: 100.0, h: 100.0, dx: 0.0, dy: 0.0 };
    }
    let m = 10.0;
    Page { w: hi.0 - lo.0 + 2.0 * m, h: hi.1 - lo.1 + 2.0 * m, dx: m - lo.0, dy: m - lo.1 }
}

fn ink(c: Color32, color: bool) -> Color32 {
    if color && !is_grayish(c) { c } else { Color32::BLACK }
}

fn width(ln: Ln) -> f64 {
    ln.width_mm(S_MAIN) as f64
}

/// Образец штрихов с учётом скруглённых концов (штрих удлиняется на толщину).
fn dashes(ln: Ln) -> Vec<f64> {
    let w = width(ln);
    ln.pattern_mm().iter().enumerate().map(|(i, x)| if i % 2 == 0 { (*x as f64 - w).max(0.0) } else { *x as f64 + w }).collect()
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Текст файла SVG (размеры в мм).
pub fn to_svg(c: &Capture) -> String {
    let ps = prims(c);
    let pg = page(c, &ps);
    let x = |p: (f64, f64)| p.0 + pg.dx;
    let y = |p: (f64, f64)| pg.h - (p.1 + pg.dy);
    let pts = |v: &[(f64, f64)]| v.iter().map(|p| format!("{:.3},{:.3}", x(*p), y(*p))).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    let _ = writeln!(o, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        o,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}mm" height="{h:.2}mm" viewBox="0 0 {w:.3} {h:.3}">"#,
        w = pg.w,
        h = pg.h
    );
    let _ = writeln!(o, r#"<rect width="100%" height="100%" fill="white"/>"#);
    let _ = writeln!(o, r#"<g fill="none" stroke-linecap="round" stroke-linejoin="round">"#);
    for p in &ps {
        match p {
            Prim::Line { pts: v, ln, color } => {
                let d = dashes(*ln);
                let dash = if d.is_empty() {
                    String::new()
                } else {
                    format!(r#" stroke-dasharray="{}""#, d.iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" "))
                };
                let _ = writeln!(
                    o,
                    r#"<polyline class="{}" points="{}" stroke="{}" stroke-width="{:.2}"{dash}/>"#,
                    ln.layer().to_lowercase(),
                    pts(v),
                    hex(ink(*color, c.color)),
                    width(*ln)
                );
            }
            Prim::Dot { c: q, r, color, fill } => {
                let col = hex(ink(*color, c.color));
                let paint = if *fill {
                    format!(r#"fill="{col}" stroke="none""#)
                } else {
                    format!(r#"stroke="{col}" stroke-width="{:.2}""#, width(Ln::Thin))
                };
                let _ = writeln!(o, r#"<circle cx="{:.3}" cy="{:.3}" r="{r:.2}" {paint}/>"#, x(*q), y(*q));
            }
            Prim::Text { pos, h, text, color, angle } => {
                // буквы — залитые контуры шрифта ГОСТ тип Б, одним путём на подпись
                let mut d = String::new();
                for poly in text_polys(*pos, *h, text, *angle) {
                    for (i, q) in poly.iter().enumerate() {
                        let _ = write!(d, "{}{:.3} {:.3} ", if i == 0 { "M" } else { "L" }, x(*q), y(*q));
                    }
                    d.push_str("Z ");
                }
                let _ = writeln!(
                    o,
                    r#"<path fill="{}" stroke="none" fill-rule="nonzero" d="{}"><title>{}</title></path>"#,
                    hex(ink(*color, c.color)),
                    d.trim_end(),
                    esc(text)
                );
            }
        }
    }
    let _ = writeln!(o, "</g>\n</svg>");
    o
}

/// Текст файла PDF (одна страница, векторно, только ASCII).
pub fn to_pdf(c: &Capture) -> String {
    let ps = prims(c);
    let pg = page(c, &ps);
    let k = 72.0 / 25.4;
    let x = |p: (f64, f64)| (p.0 + pg.dx) * k;
    let y = |p: (f64, f64)| (p.1 + pg.dy) * k;
    let rgb = |col: Color32| {
        let c2 = ink(col, c.color);
        format!("{:.3} {:.3} {:.3}", c2.r() as f64 / 255.0, c2.g() as f64 / 255.0, c2.b() as f64 / 255.0)
    };
    let mut s = String::new();
    s.push_str("1 J 1 j\n");
    let poly = |s: &mut String, v: &[(f64, f64)]| {
        for (i, p) in v.iter().enumerate() {
            let _ = writeln!(s, "{:.3} {:.3} {}", x(*p), y(*p), if i == 0 { "m" } else { "l" });
        }
        s.push_str("S\n");
    };
    for p in &ps {
        match p {
            Prim::Line { pts, ln, color } => {
                let d: Vec<String> = dashes(*ln).iter().map(|v| format!("{:.3}", v * k)).collect();
                let _ = writeln!(s, "{} RG {:.3} w [{}] 0 d", rgb(*color), width(*ln) * k, d.join(" "));
                poly(&mut s, pts);
            }
            Prim::Dot { c: q, r, color, fill } => {
                let (cx, cy, r) = (x(*q), y(*q), r * k);
                let m = 0.552_285 * r;
                let _ = writeln!(s, "{} rg {} RG {:.3} w [] 0 d", rgb(*color), rgb(*color), width(Ln::Thin) * k);
                let _ = writeln!(s, "{:.3} {:.3} m", cx + r, cy);
                for (a, b, c2, d, e, f) in [
                    (cx + r, cy + m, cx + m, cy + r, cx, cy + r),
                    (cx - m, cy + r, cx - r, cy + m, cx - r, cy),
                    (cx - r, cy - m, cx - m, cy - r, cx, cy - r),
                    (cx + m, cy - r, cx + r, cy - m, cx + r, cy),
                ] {
                    let _ = writeln!(s, "{a:.3} {b:.3} {c2:.3} {d:.3} {e:.3} {f:.3} c");
                }
                s.push_str(if *fill { "f\n" } else { "S\n" });
            }
            Prim::Text { pos, h, text, color, angle } => {
                // буквы — залитые контуры (правило ненулевого обхода — оператор f)
                let _ = writeln!(s, "{} rg", rgb(*color));
                let polys = text_polys(*pos, *h, text, *angle);
                for v in &polys {
                    for (i, p) in v.iter().enumerate() {
                        let _ = writeln!(s, "{:.3} {:.3} {}", x(*p), y(*p), if i == 0 { "m" } else { "l" });
                    }
                    s.push_str("h\n");
                }
                if !polys.is_empty() {
                    s.push_str("f\n");
                }
            }
        }
    }
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Contents 4 0 R /Resources << >> >>", pg.w * k, pg.h * k),
        format!("<< /Length {} >>\nstream\n{s}endstream", s.len()),
        "<< /Producer (Project Draft) >>".to_string(),
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        let _ = write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in offs {
        let _ = writeln!(out, "{o:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1);
    out
}

/// Экранная точка снимка для тестов.
#[cfg(test)]
fn sample() -> Capture {
    use crate::gost::{CapText, tagged};
    use egui::{Pos2, Stroke};
    Capture {
        o: Pos2::new(0.0, 100.0),
        s: 2.0,
        page: None,
        color: false,
        shapes: vec![
            Shape::line_segment([Pos2::new(0.0, 100.0), Pos2::new(20.0, 80.0)], Stroke::new(1.6, Color32::RED)),
            tagged(Ln::Hidden, vec![Pos2::new(0.0, 60.0), Pos2::new(40.0, 60.0)], Stroke::new(0.9, Color32::RED)),
            Shape::circle_filled(Pos2::new(10.0, 90.0), 3.5, Color32::BLUE),
        ],
        texts: vec![CapText { pos: Pos2::new(30.0, 90.0), h: 7.0, text: "A′".into(), color: Color32::BLACK, angle: 0.0 }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_and_pdf() {
        let c = sample();
        let ps = prims(&c);
        assert_eq!(ps.len(), 4);
        let svg = to_svg(&c);
        assert!(svg.contains("stroke-dasharray"), "невидимая линия — штриховая");
        assert!(svg.contains(r#"class="main""#) && svg.contains(r#"class="hidden""#));
        assert!(svg.contains("<title>A′</title>"));
        assert!(svg.contains("stroke=\"#000000\""), "на листе — чёрным");
        let pdf = to_pdf(&c);
        assert!(pdf.is_ascii());
        assert!(pdf.starts_with("%PDF-1.4") && pdf.ends_with("%%EOF\n"));
        // таблица ссылок указывает на объекты
        let xref = pdf.rfind("startxref\n").unwrap();
        let off: usize = pdf[xref + 10..].lines().next().unwrap().parse().unwrap();
        assert!(pdf[off..].starts_with("xref"));
        let o4 = pdf.find("4 0 obj").unwrap();
        assert!(pdf.contains(&format!("{o4:010} 00000 n")));
        // длина потока совпадает
        let st = pdf.find("stream\n").unwrap() + 7;
        let en = pdf.find("endstream").unwrap();
        let len: usize = pdf[pdf.find("/Length ").unwrap() + 8..].split_whitespace().next().unwrap().parse().unwrap();
        assert_eq!(en - st, len);
        assert!(pdf.contains("] 0 d"));
    }

    #[test]
    fn sheet_page() {
        let mut c = sample();
        c.page = Some((210.0, 297.0));
        let svg = to_svg(&c);
        assert!(svg.contains(r#"width="210.00mm" height="297.00mm""#));
    }
}
