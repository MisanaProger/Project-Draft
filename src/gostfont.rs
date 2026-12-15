//! Чертёжный шрифт ГОСТ 2.304-81, тип Б: «OpenGost Type B TT» (свободный шрифт,
//! SIL OFL 1.1, assets/fonts/LICENSE-OpenGost.txt) с наклоном 75°.
//!
//! Буквы берутся из файла шрифта, встроенного в программу, — контурами. Наклон
//! делается сдвигом контуров, поэтому подписи одинаковы на экране (заливка
//! треугольниками), в SVG и PDF (заливка контуров) и не требуют шрифтов в системе.
//! Размер `h` — высота прописных букв.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

/// Файл шрифта.
pub static TTF: &[u8] = include_bytes!("../assets/fonts/OpenGostTypeB-Regular.ttf");

/// Тангенс наклона букв (75° к строке).
pub const SLANT: f32 = 0.267_949;

/// Контур в единицах высоты прописной буквы (h = 1), ось y вверх, с наклоном.
pub type Contour = Vec<[f32; 2]>;

/// Буква: замкнутые контуры, треугольники заливки и ширина с интервалом (в h).
#[derive(Clone, Default)]
pub struct Glyph {
    pub contours: Vec<Contour>,
    /// Вершины и тройки индексов заливки.
    pub verts: Vec<[f32; 2]>,
    pub tris: Vec<u32>,
    pub adv: f32,
}

/// Знаки, которых нет в шрифте, — похожими из него.
fn subst(c: char) -> char {
    match c {
        'Ø' | 'ø' => '⌀',
        _ => c,
    }
}

/// Сборщик контуров: кривые разбиваются на отрезки.
struct Pen {
    k: f32,
    out: Vec<Contour>,
    cur: Contour,
    last: [f32; 2],
}

impl Pen {
    fn pt(&self, x: f32, y: f32) -> [f32; 2] {
        let (x, y) = (x * self.k, y * self.k);
        [x + y * SLANT, y]
    }
    fn flush(&mut self) {
        if self.cur.len() > 2 {
            self.out.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.last = [x, y];
        let p = self.pt(x, y);
        self.cur.push(p);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.last = [x, y];
        let p = self.pt(x, y);
        self.cur.push(p);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let [x0, y0] = self.last;
        const N: usize = 6;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            let p = self.pt(u * u * x0 + 2.0 * u * t * cx + t * t * x, u * u * y0 + 2.0 * u * t * cy + t * t * y);
            self.cur.push(p);
        }
        self.last = [x, y];
    }
    fn curve_to(&mut self, c0x: f32, c0y: f32, c1x: f32, c1y: f32, x: f32, y: f32) {
        let [x0, y0] = self.last;
        const N: usize = 8;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let p = self.pt(a * x0 + b * c0x + c * c1x + d * x, a * y0 + b * c0y + c * c1y + d * y);
            self.cur.push(p);
        }
        self.last = [x, y];
    }
    fn close(&mut self) {
        self.flush();
    }
}

/// Треугольники заливки контуров (правило ненулевого обхода).
fn tessellate(contours: &[Contour]) -> (Vec<[f32; 2]>, Vec<u32>) {
    use lyon_tessellation::geometry_builder::{BuffersBuilder, VertexBuffers};
    use lyon_tessellation::math::point;
    use lyon_tessellation::path::Path;
    use lyon_tessellation::{FillOptions, FillRule, FillTessellator, FillVertex};
    let mut b = Path::builder();
    for c in contours {
        b.begin(point(c[0][0], c[0][1]));
        for p in &c[1..] {
            b.line_to(point(p[0], p[1]));
        }
        b.end(true);
    }
    let path = b.build();
    let mut buf: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let opts = FillOptions::tolerance(0.002).with_fill_rule(FillRule::NonZero);
    let res =
        FillTessellator::new().tessellate_path(&path, &opts, &mut BuffersBuilder::new(&mut buf, |v: FillVertex| v.position().to_array()));
    if res.is_err() {
        return (Vec::new(), Vec::new());
    }
    (buf.vertices, buf.indices)
}

fn load(c: char) -> Glyph {
    let font = FontRef::new(TTF).expect("встроенный шрифт");
    let loc = LocationRef::default();
    // высота прописных — в OS/2 (у OpenGost — 1000 при 1700 на кегль)
    let cap = font.metrics(Size::unscaled(), loc).cap_height.filter(|v| *v > 0.0).unwrap_or(1000.0);
    let k = 1.0 / cap;
    let charmap = font.charmap();
    let gid = charmap.map(subst(c)).or_else(|| charmap.map('□')).unwrap_or_default();
    let adv = font.glyph_metrics(Size::unscaled(), loc).advance_width(gid).unwrap_or(cap * 0.6) * k;
    let mut pen = Pen { k, out: Vec::new(), cur: Vec::new(), last: [0.0; 2] };
    if let Some(g) = font.outline_glyphs().get(gid) {
        let _ = g.draw(DrawSettings::unhinted(Size::unscaled(), loc), &mut pen);
    }
    pen.flush();
    let (verts, tris) = tessellate(&pen.out);
    Glyph { contours: pen.out, verts, tris, adv }
}

/// Буква шрифта (из кеша).
pub fn glyph(c: char) -> Rc<Glyph> {
    thread_local! {
        static CACHE: RefCell<HashMap<char, Rc<Glyph>>> = RefCell::new(HashMap::new());
    }
    if let Some(g) = CACHE.with(|m| m.borrow().get(&c).cloned()) {
        return g;
    }
    let g = Rc::new(load(c));
    CACHE.with(|m| m.borrow_mut().insert(c, g.clone()));
    g
}

/// Есть ли в шрифте все знаки строки.
#[cfg(test)]
pub fn covers(text: &str) -> bool {
    let font = FontRef::new(TTF).unwrap();
    let cm = font.charmap();
    text.chars().all(|c| c == ' ' || cm.map(subst(c)).is_some())
}

/// Буквы строки: сдвиг каждой по строке (в долях h) и сама буква.
pub fn layout(text: &str) -> Vec<(f32, Rc<Glyph>)> {
    let mut x = 0.0f32;
    text.chars()
        .map(|c| {
            let g = glyph(c);
            let at = x;
            x += g.adv;
            (at, g)
        })
        .collect()
}

/// Ширина строки высотой `h` (по ширинам букв шрифта).
pub fn width(text: &str, h: f32) -> f32 {
    text.chars().map(|c| glyph(c).adv).sum::<f32>() * h
}

/// Контуры строки высотой `h` с наклоном 75°: начало — левый конец базовой
/// линии, ось y вверх.
pub fn outlines(text: &str, h: f32) -> Vec<Vec<[f32; 2]>> {
    let mut out = Vec::new();
    for (x, g) in layout(text) {
        for c in &g.contours {
            out.push(c.iter().map(|p| [(x + p[0]) * h, p[1] * h]).collect());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_covered() {
        assert!(covers("АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ абвгдеёжзийклмнопрстуфхцчшщъыьэюя"));
        assert!(covers("ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789"));
        assert!(covers("A′B″ π₁ Σ⁰ α≡β ∠ 1:2,5 (Разраб.) № 3"));
        assert!(covers("Ø20 □15 ±0,5 R10 45°"));
    }

    #[test]
    fn metrics() {
        // прописная — высотой h, наклон 75°
        let s = outlines("Н", 10.0);
        let ymax = s.iter().flatten().map(|p| p[1]).fold(0.0f32, f32::max);
        let ymin = s.iter().flatten().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((ymax - ymin - 10.0).abs() < 0.2, "{ymin}…{ymax}");
        let top = s.iter().flatten().filter(|p| p[1] > 9.9).map(|p| p[0]).fold(f32::MAX, f32::min);
        let bot = s.iter().flatten().filter(|p| p[1] < 0.1).map(|p| p[0]).fold(f32::MAX, f32::min);
        assert!((top - bot - 10.0 * SLANT).abs() < 0.3, "наклон: {top} {bot}");
        // строчные — 7/10 h (ГОСТ 2.304, тип Б)
        let s = outlines("н", 10.0);
        let ymax = s.iter().flatten().map(|p| p[1]).fold(0.0f32, f32::max);
        assert!((ymax - 7.0).abs() < 0.2);
        // ширина строки — сумма ширин букв, буквы залиты
        assert!((width("НН", 10.0) - 2.0 * width("Н", 10.0)).abs() < 1e-4);
        assert!(!glyph('О').tris.is_empty());
        assert!(width("₁", 10.0) < width("1", 10.0));
    }
}
