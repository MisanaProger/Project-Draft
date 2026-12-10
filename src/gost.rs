//! Оформление чертежа по ГОСТ: типы линий (ГОСТ 2.303), лист с рамкой и
//! основной надписью (ГОСТ 2.301, 2.104), подписи чертёжным шрифтом (ГОСТ 2.304).
//!
//! Эпюр рисуется фигурами egui. Линии, у которых важен тип (штриховые,
//! штрихпунктирные, линии связи, оси), помечаются: такая фигура хранит саму
//! ломаную и её тип, а штрихи строятся в конце — по экранному образцу или, в
//! режиме листа, по ГОСТ в миллиметрах бумаги. Экспорт (DXF, SVG, PDF) берёт
//! помеченные ломаные целиком и задаёт тип линии сам.

use egui::epaint::{CircleShape, PathShape, PathStroke};
use crate::gostfont::SLANT;
use egui::{Color32, Pos2, Shape, Stroke, Vec2};
use serde::{Deserialize, Serialize};

/// Тип линии по ГОСТ 2.303.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ln {
    /// Сплошная основная.
    Main,
    /// Сплошная тонкая (оси, рамка граф основной надписи).
    Thin,
    /// Штриховая — невидимые участки.
    Hidden,
    /// Линии связи (на экране — штрихом, на листе — сплошные тонкие).
    Link,
    /// Вспомогательные построения (как линии связи).
    Construct,
    /// Штрихпунктирная тонкая — оси.
    Center,
    /// Штрихпунктирная с двумя точками — линии сгиба.
    Fold,
}

impl Ln {
    const ALL: [Ln; 7] = [Ln::Main, Ln::Thin, Ln::Hidden, Ln::Link, Ln::Construct, Ln::Center, Ln::Fold];
    fn code(self) -> f32 {
        Self::ALL.iter().position(|x| *x == self).unwrap_or(0) as f32
    }
    /// Слой DXF.
    pub fn layer(self) -> &'static str {
        match self {
            Ln::Main => "MAIN",
            Ln::Thin => "THIN",
            Ln::Hidden => "HIDDEN",
            Ln::Link => "LINKS",
            Ln::Construct => "BUILD",
            Ln::Center => "CENTER",
            Ln::Fold => "PHANTOM",
        }
    }
    /// Толщина на листе, мм (S — толщина основной линии).
    pub fn width_mm(self, s: f32) -> f32 {
        match self {
            Ln::Main => s,
            _ => (s / 2.5).max(0.18),
        }
    }
    /// Образец штрихов на листе, мм: штрих, промежуток, …; штрих 0 — точка.
    pub fn pattern_mm(self) -> &'static [f32] {
        match self {
            Ln::Hidden => &[4.0, 1.5],
            Ln::Center => &[12.0, 2.0, 0.0, 2.0],
            Ln::Fold => &[12.0, 2.0, 0.0, 1.5, 0.0, 2.0],
            _ => &[],
        }
    }
    /// Образец штрихов на экране, пиксели.
    fn pattern_px(self) -> &'static [f32] {
        match self {
            Ln::Hidden => &[6.0, 3.5],
            Ln::Link => &[5.0, 3.0],
            Ln::Construct => &[4.0, 3.0],
            Ln::Center => &[12.0, 3.0, 0.0, 3.0],
            Ln::Fold => &[18.0, 3.0, 0.0, 3.0, 0.0, 3.0],
            _ => &[],
        }
    }
}

/// Толщина S основной линии на листе, мм.
pub const S_MAIN: f32 = 0.7;

/// Непомеченная сплошная линия: основная или тонкая — по экранной толщине.
pub fn class_of(width: f32) -> Ln {
    if width >= 1.15 { Ln::Main } else { Ln::Thin }
}

const MARK_X: f32 = -7.25e30;

/// Помеченная ломаная: фигура-метка (невидимая) и сама ломаная.
pub fn tagged(kind: Ln, pts: Vec<Pos2>, stroke: Stroke) -> Shape {
    let mark = Shape::Circle(CircleShape {
        center: Pos2::new(MARK_X, kind.code()),
        radius: 0.0,
        fill: Color32::TRANSPARENT,
        stroke: Stroke::NONE,
    });
    Shape::Vec(vec![mark, Shape::line(pts, stroke)])
}

/// Тип и ломаная помеченной фигуры.
pub fn tag_of(sh: &Shape) -> Option<(Ln, &PathShape)> {
    let Shape::Vec(v) = sh else { return None };
    match v.as_slice() {
        [Shape::Circle(c), Shape::Path(p)] if c.center.x == MARK_X => {
            Some((Ln::ALL[(c.center.y as usize).min(Ln::ALL.len() - 1)], p))
        }
        _ => None,
    }
}

/// Цвет сплошной обводки ломаной.
pub fn path_color(p: &PathShape) -> Option<Color32> {
    match p.stroke.color {
        egui::epaint::ColorMode::Solid(c) => Some(c),
        _ => None,
    }
}

/// Серый (ахроматический) цвет — на листе печатается чёрным.
pub fn is_grayish(c: Color32) -> bool {
    let (r, g, b) = (c.r() as i32, c.g() as i32, c.b() as i32);
    r.max(g).max(b) - r.min(g).min(b) < 30
}

/// Как рисовать: на экране или как лист бумаги (по ГОСТ, в масштабе вида).
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub sheet: bool,
    /// Пикселей на миллиметр бумаги.
    pub mm: f32,
    /// Сохранять цвета объектов (иначе на листе всё чёрное).
    pub color: bool,
}

impl Style {
    pub fn screen() -> Self {
        Self { sheet: false, mm: 1.0, color: true }
    }
    /// Цвет линии на листе.
    pub fn ink(&self, c: Color32) -> Color32 {
        if !self.sheet || c.a() < 200 {
            c
        } else if self.color && !is_grayish(c) {
            Color32::from_rgb(c.r(), c.g(), c.b())
        } else {
            Color32::from_rgb(20, 20, 20)
        }
    }
    fn width(&self, kind: Ln) -> f32 {
        (kind.width_mm(S_MAIN) * self.mm).max(if kind == Ln::Main { 1.2 } else { 0.7 })
    }
}

/// Штрихи ломаной по образцу (штрих, промежуток, …; штрих 0 — точка).
pub fn dash(pts: &[Pos2], pattern: &[f32], st: Stroke, out: &mut Vec<Shape>) {
    if pattern.len() < 2 || pattern.iter().sum::<f32>() <= 0.0 {
        out.push(Shape::line(pts.to_vec(), st));
        return;
    }
    let mut k = 0usize; // элемент образца
    let mut left = pattern[0]; // остаток текущего элемента
    let mut cur: Vec<Pos2> = Vec::new();
    let dot = |q: Pos2, out: &mut Vec<Shape>| out.push(Shape::circle_filled(q, (st.width * 0.6).max(0.6), st.color));
    if pattern[0] == 0.0 && !pts.is_empty() {
        dot(pts[0], out);
    } else if !pts.is_empty() {
        cur.push(pts[0]);
    }
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b - a).length();
        if len < 1e-6 {
            continue;
        }
        let d = (b - a) / len;
        let mut t = 0.0f32;
        loop {
            if len - t < left {
                left -= len - t;
                if k.is_multiple_of(2) {
                    cur.push(b);
                }
                break;
            }
            t += left;
            let q = a + d * t;
            if k.is_multiple_of(2) {
                cur.push(q);
                if cur.len() > 1 {
                    out.push(Shape::line(std::mem::take(&mut cur), st));
                }
                cur.clear();
            }
            k = (k + 1) % pattern.len();
            left = pattern[k];
            if k.is_multiple_of(2) {
                if left == 0.0 {
                    dot(q, out);
                } else {
                    cur.push(q);
                }
            }
        }
    }
    if cur.len() > 1 && cur.windows(2).any(|w| (w[1] - w[0]).length() > 1e-4) {
        out.push(Shape::line(cur, st));
    }
}

/// Превратить помеченные ломаные в штрихи и, в режиме листа, привести толщины
/// и цвета к ГОСТ.
pub fn realize(shapes: Vec<Shape>, s: &Style) -> Vec<Shape> {
    let mut out = Vec::with_capacity(shapes.len());
    for sh in shapes {
        realize_one(sh, s, &mut out);
    }
    out
}

fn realize_one(sh: Shape, s: &Style, out: &mut Vec<Shape>) {
    if let Some((kind, p)) = tag_of(&sh) {
        let Some(col) = path_color(p) else { return };
        let pts = if p.closed && !p.points.is_empty() {
            let mut v = p.points.clone();
            v.push(v[0]);
            v
        } else {
            p.points.clone()
        };
        if s.sheet && col.a() >= 200 {
            let st = Stroke::new(s.width(if kind == Ln::Main { Ln::Main } else { Ln::Thin }), s.ink(col));
            let pat: Vec<f32> = kind.pattern_mm().iter().map(|x| x * s.mm).collect();
            dash(&pts, &pat, st, out);
        } else {
            dash(&pts, kind.pattern_px(), Stroke::new(p.stroke.width, col), out);
        }
        return;
    }
    if !s.sheet {
        out.push(sh);
        return;
    }
    match sh {
        Shape::Vec(v) => {
            for x in v {
                realize_one(x, s, out);
            }
        }
        Shape::LineSegment { points, stroke } if stroke.color.a() >= 200 => {
            out.push(Shape::line_segment(points, Stroke::new(s.width(class_of(stroke.width)), s.ink(stroke.color))));
        }
        Shape::Path(mut p) => {
            if let Some(c) = path_color(&p)
                && c.a() >= 200
                && p.stroke.width > 0.0
            {
                p.stroke = PathStroke::new(s.width(class_of(p.stroke.width)), s.ink(c));
            }
            // заливки на листе не печатаются
            if p.fill != Color32::TRANSPARENT {
                if p.stroke.width <= 0.0 {
                    return;
                }
                p.fill = Color32::TRANSPARENT;
            }
            out.push(Shape::Path(p));
        }
        Shape::Circle(mut c) => {
            if c.fill.a() >= 200 {
                // точка — кружок диаметром около 1 мм
                c.radius = (0.5 * s.mm).max(1.5);
                c.fill = s.ink(c.fill);
            } else if c.stroke.color.a() >= 200 && c.stroke.width > 0.0 {
                c.radius = (1.0 * s.mm).max(2.5);
                c.stroke = Stroke::new(s.width(Ln::Thin), s.ink(c.stroke.color));
            }
            out.push(Shape::Circle(c));
        }
        Shape::Mesh(_) | Shape::Rect(_) => {}
        other => out.push(other),
    }
}

/// Подпись, нарисованная чертёжным шрифтом: левый конец базовой линии
/// (экран), высота прописных в пикселях.
#[derive(Clone, Debug)]
pub struct CapText {
    pub pos: Pos2,
    pub h: f32,
    pub text: String,
    pub color: Color32,
    /// Поворот строки против часовой стрелки на бумаге (радианы).
    pub angle: f32,
}

/// Линии подписи чертёжным шрифтом на экране (ось y экрана — вниз).
pub fn text_shapes(t: &CapText, s: &Style) -> Vec<Shape> {
    let w = (t.h / 10.0 * if s.sheet { 0.9 } else { 1.0 }).max(0.8);
    let st = Stroke::new(w, s.ink(t.color));
    let (sn, cs) = t.angle.sin_cos();
    crate::gostfont::strokes(&t.text, t.h)
        .into_iter()
        .map(|poly| {
            let pts: Vec<Pos2> =
                poly.iter().map(|p| t.pos + Vec2::new(p[0] * cs - p[1] * sn, -(p[0] * sn + p[1] * cs))).collect();
            if pts.len() == 2 && (pts[0] - pts[1]).length() < 0.3 * w {
                Shape::circle_filled(pts[0], w * 0.6, st.color)
            } else {
                Shape::line(pts, st)
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Лист

/// Формат листа (ГОСТ 2.301).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Format {
    #[default]
    A4,
    /// A3, горизонтально.
    A3,
    /// A3, вертикально.
    A3v,
    /// A2, горизонтально.
    A2,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::A4, Format::A3, Format::A3v, Format::A2];
    /// Ширина и высота, мм.
    pub fn size(self) -> (f32, f32) {
        match self {
            Format::A4 => (210.0, 297.0),
            Format::A3 => (420.0, 297.0),
            Format::A3v => (297.0, 420.0),
            Format::A2 => (594.0, 420.0),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Format::A4 => "A4 (210×297)",
            Format::A3 => "A3 горизонтальный (420×297)",
            Format::A3v => "A3 вертикальный (297×420)",
            Format::A2 => "A2 горизонтальный (594×420)",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Format::A4 => "A4",
            Format::A3 | Format::A3v => "A3",
            Format::A2 => "A2",
        }
    }
}

/// Масштабы по ГОСТ 2.302: (бумага, модель).
pub const SCALES: [(f64, f64); 10] =
    [(1.0, 5.0), (1.0, 4.0), (1.0, 2.5), (1.0, 2.0), (1.0, 1.0), (2.0, 1.0), (2.5, 1.0), (4.0, 1.0), (5.0, 1.0), (10.0, 1.0)];

pub fn scale_label(s: (f64, f64)) -> String {
    let f = |x: f64| crate::scene::fmt(x).replace('.', ",");
    format!("{}:{}", f(s.0), f(s.1))
}

/// Лист чертежа: формат, масштаб, положение и графы основной надписи.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetDoc {
    pub format: Format,
    /// Масштаб: бумага : модель.
    pub scale: (f64, f64),
    /// Левый верхний угол листа в координатах эпюра (единицы модели от O,
    /// ось y вниз); None — по центру чертежа при первом показе.
    pub pos: Option<(f64, f64)>,
    /// Наименование (графа 1).
    pub title: String,
    /// Обозначение документа (графа 2).
    pub code: String,
    /// Материал или группа (графа 3).
    pub material: String,
    /// Организация (графа 9).
    pub org: String,
    pub author: String,
    pub checker: String,
    pub approver: String,
    pub date: String,
    /// Номер листа и число листов.
    pub sheet_no: u32,
    pub sheets: u32,
}

impl Default for SheetDoc {
    fn default() -> Self {
        Self {
            format: Format::A4,
            scale: (1.0, 1.0),
            pos: None,
            title: "Эпюр".into(),
            code: "НГ.01.00.00".into(),
            material: String::new(),
            org: String::new(),
            author: String::new(),
            checker: String::new(),
            approver: String::new(),
            date: String::new(),
            sheet_no: 1,
            sheets: 1,
        }
    }
}

impl SheetDoc {
    /// Миллиметров бумаги на единицу модели.
    pub fn k(&self) -> f64 {
        self.scale.0 / self.scale.1
    }
    /// Рабочее поле внутри рамки над основной надписью (мм от левого верхнего угла листа).
    pub fn field(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.format.size();
        (20.0, 5.0, w - 5.0, h - 5.0 - 55.0)
    }
    /// Поставить лист так, чтобы чертёж (габарит в координатах эпюра) оказался
    /// в середине рабочего поля.
    pub fn center_on(&mut self, lo: (f64, f64), hi: (f64, f64)) {
        let (x0, y0, x1, y1) = self.field();
        let k = self.k();
        let cx = (x0 + x1) as f64 * 0.5 / k;
        let cy = (y0 + y1) as f64 * 0.5 / k;
        self.pos = Some(((lo.0 + hi.0) * 0.5 - cx, (lo.1 + hi.1) * 0.5 - cy));
    }
    /// Подобрать масштаб, при котором чертёж помещается в рабочее поле.
    pub fn fit_scale(&mut self, lo: (f64, f64), hi: (f64, f64)) {
        let (x0, y0, x1, y1) = self.field();
        let (w, h) = (((hi.0 - lo.0) * 1.1).max(1e-6), ((hi.1 - lo.1) * 1.1).max(1e-6));
        let fits = |s: &(f64, f64)| {
            let k = s.0 / s.1;
            w * k <= (x1 - x0) as f64 && h * k <= (y1 - y0) as f64
        };
        // из подходящих — наибольший, но не крупнее 1:1, если 1:1 помещается
        let best = SCALES.iter().rev().find(|s| fits(s) && s.0 / s.1 <= 1.0).or_else(|| SCALES.iter().rev().find(|s| fits(s)));
        self.scale = *best.unwrap_or(&SCALES[0]);
    }
}

/// Линии рамки и основной надписи и подписи граф, в мм от левого верхнего угла
/// листа (ось y вниз).
pub struct SheetDraw {
    pub lines: Vec<(Ln, [(f32, f32); 2])>,
    /// Левый конец базовой линии, высота шрифта, текст.
    pub texts: Vec<((f32, f32), f32, String)>,
}

/// Текст в ячейке: по центру (или слева с отступом), с уменьшением по ширине.
#[allow(clippy::too_many_arguments)]
fn cell(texts: &mut Vec<((f32, f32), f32, String)>, x0: f32, y0: f32, x1: f32, y1: f32, h: f32, t: &str, center: bool) {
    if t.trim().is_empty() {
        return;
    }
    let mut h = h.min((y1 - y0) * 0.7);
    let avail = (x1 - x0) - 2.4;
    let w = crate::gostfont::width(t, h) + h * SLANT;
    if w > avail {
        h *= avail / w;
    }
    let w = crate::gostfont::width(t, h) + h * SLANT;
    let x = if center { (x0 + x1 - w) * 0.5 } else { x0 + 0.8 };
    texts.push(((x, (y0 + y1) * 0.5 + h * 0.5), h, t.to_string()));
}

/// Рамка (ГОСТ 2.301) и основная надпись по форме 1 ГОСТ 2.104.
pub fn sheet_draw(d: &SheetDoc) -> SheetDraw {
    let (w, h) = d.format.size();
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    let mut l = |k: Ln, a: (f32, f32), b: (f32, f32)| lines.push((k, [a, b]));
    // внешняя рамка формата — тонкая, внутренняя — основная
    l(Ln::Thin, (0.0, 0.0), (w, 0.0));
    l(Ln::Thin, (w, 0.0), (w, h));
    l(Ln::Thin, (w, h), (0.0, h));
    l(Ln::Thin, (0.0, h), (0.0, 0.0));
    let (fx0, fy0, fx1, fy1) = (20.0, 5.0, w - 5.0, h - 5.0);
    l(Ln::Main, (fx0, fy0), (fx1, fy0));
    l(Ln::Main, (fx1, fy0), (fx1, fy1));
    l(Ln::Main, (fx1, fy1), (fx0, fy1));
    l(Ln::Main, (fx0, fy1), (fx0, fy0));
    // основная надпись 185×55 в правом нижнем углу
    let (x0, y0) = (fx1 - 185.0, fy1 - 55.0);
    let p = |x: f32, y: f32| (x0 + x, y0 + y);
    l(Ln::Main, p(0.0, 0.0), p(185.0, 0.0));
    l(Ln::Main, p(0.0, 0.0), p(0.0, 55.0));
    // левая часть: графы изменений и подписей
    l(Ln::Main, p(7.0, 0.0), p(7.0, 25.0));
    for x in [17.0, 40.0, 55.0, 65.0] {
        l(Ln::Main, p(x, 0.0), p(x, 55.0));
    }
    for k in 1..11 {
        let y = k as f32 * 5.0;
        l(if k == 5 { Ln::Main } else { Ln::Thin }, p(0.0, y), p(65.0, y));
    }
    // середина и правая часть
    l(Ln::Main, p(65.0, 15.0), p(185.0, 15.0));
    l(Ln::Main, p(65.0, 40.0), p(185.0, 40.0));
    l(Ln::Main, p(135.0, 15.0), p(135.0, 55.0));
    l(Ln::Main, p(135.0, 20.0), p(185.0, 20.0));
    l(Ln::Main, p(135.0, 35.0), p(185.0, 35.0));
    l(Ln::Thin, p(140.0, 20.0), p(140.0, 35.0));
    l(Ln::Thin, p(145.0, 20.0), p(145.0, 35.0));
    l(Ln::Main, p(150.0, 15.0), p(150.0, 35.0));
    l(Ln::Main, p(167.0, 15.0), p(167.0, 35.0));
    l(Ln::Main, p(155.0, 35.0), p(155.0, 40.0));

    let mut c = |a: f32, b: f32, cc: f32, dd: f32, hh: f32, t: &str, center: bool| {
        cell(&mut texts, x0 + a, y0 + b, x0 + cc, y0 + dd, hh, t, center)
    };
    for (a, b, t) in [(0.0, 7.0, "Изм."), (7.0, 17.0, "Лист"), (17.0, 40.0, "№ докум."), (40.0, 55.0, "Подп."), (55.0, 65.0, "Дата")] {
        c(a, 20.0, b, 25.0, 2.5, t, true);
    }
    let rows = [
        ("Разраб.", d.author.as_str()),
        ("Пров.", d.checker.as_str()),
        ("Т.контр.", ""),
        ("", ""),
        ("Н.контр.", ""),
        ("Утв.", d.approver.as_str()),
    ];
    for (i, (role, who)) in rows.iter().enumerate() {
        let y = 25.0 + i as f32 * 5.0;
        c(0.0, y, 17.0, y + 5.0, 2.5, role, false);
        c(17.0, y, 40.0, y + 5.0, 2.5, who, false);
        if i == 0 {
            c(55.0, y, 65.0, y + 5.0, 2.5, &d.date, true);
        }
    }
    c(65.0, 0.0, 185.0, 15.0, 7.0, &d.code, true);
    // наименование — до двух строк
    let words: Vec<&str> = d.title.split_whitespace().collect();
    if crate::gostfont::width(&d.title, 5.0) > 66.0 && words.len() > 1 {
        let mid = (1..words.len())
            .min_by(|a, b| {
                let f = |k: usize| (words[..k].join(" ").len() as i64 - words[k..].join(" ").len() as i64).abs();
                f(*a).cmp(&f(*b))
            })
            .unwrap_or(1);
        c(65.0, 17.0, 135.0, 27.5, 5.0, &words[..mid].join(" "), true);
        c(65.0, 27.5, 135.0, 38.0, 5.0, &words[mid..].join(" "), true);
    } else {
        c(65.0, 15.0, 135.0, 40.0, 5.0, &d.title, true);
    }
    c(135.0, 15.0, 150.0, 20.0, 2.5, "Лит.", true);
    c(150.0, 15.0, 167.0, 20.0, 2.5, "Масса", true);
    c(167.0, 15.0, 185.0, 20.0, 2.5, "Масштаб", true);
    c(167.0, 20.0, 185.0, 35.0, 5.0, &scale_label(d.scale), true);
    c(135.0, 35.0, 155.0, 40.0, 2.5, &format!("Лист {}", d.sheet_no), false);
    c(155.0, 35.0, 185.0, 40.0, 2.5, &format!("Листов {}", d.sheets), false);
    c(65.0, 40.0, 135.0, 55.0, 5.0, &d.material, true);
    c(135.0, 40.0, 185.0, 55.0, 3.5, &d.org, true);
    // под рамкой справа — «Формат»
    texts.push(((w - 5.0 - 40.0, h - 1.2), 2.5, format!("Формат {}", d.format.short())));
    SheetDraw { lines, texts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_pattern() {
        let mut out = Vec::new();
        dash(&[Pos2::new(0.0, 0.0), Pos2::new(11.0, 0.0)], &[4.0, 1.5], Stroke::new(1.0, Color32::BLACK), &mut out);
        // 0–4, 5.5–9.5, 11–11 (последний штрих начинается в конце)
        let segs: Vec<(f32, f32)> = out
            .iter()
            .filter_map(|s| match s {
                Shape::Path(p) => Some((p.points[0].x, p.points.last().unwrap().x)),
                _ => None,
            })
            .collect();
        assert_eq!(segs.len(), 2);
        assert!((segs[0].1 - 4.0).abs() < 1e-4 && (segs[1].0 - 5.5).abs() < 1e-4 && (segs[1].1 - 9.5).abs() < 1e-4);
        // штрихпунктир: точки — кружки
        let mut out = Vec::new();
        dash(&[Pos2::new(0.0, 0.0), Pos2::new(40.0, 0.0)], &[12.0, 2.0, 0.0, 2.0], Stroke::new(1.0, Color32::BLACK), &mut out);
        assert!(out.iter().any(|s| matches!(s, Shape::Circle(_))));
    }

    #[test]
    fn tags_survive() {
        let t = tagged(Ln::Fold, vec![Pos2::ZERO, Pos2::new(10.0, 0.0)], Stroke::new(1.0, Color32::RED));
        let (k, p) = tag_of(&t).unwrap();
        assert_eq!(k, Ln::Fold);
        assert_eq!(p.points.len(), 2);
        let r = realize(vec![t], &Style::screen());
        assert!(r.iter().all(|s| tag_of(s).is_none()));
        let sheet = Style { sheet: true, mm: 3.0, color: false };
        let r = realize(vec![Shape::line_segment([Pos2::ZERO, Pos2::new(5.0, 0.0)], Stroke::new(1.6, Color32::RED))], &sheet);
        let Shape::LineSegment { stroke, .. } = &r[0] else { panic!() };
        assert!((stroke.width - S_MAIN * 3.0).abs() < 1e-4);
        assert_eq!(stroke.color, Color32::from_rgb(20, 20, 20));
    }

    #[test]
    fn title_block() {
        let d = SheetDoc { title: "Пересечение поверхностей вращения".into(), author: "Иванов".into(), ..Default::default() };
        let s = sheet_draw(&d);
        // все линии — внутри листа
        assert!(s.lines.iter().all(|(_, [a, b])| [a, b].iter().all(|p| p.0 >= 0.0 && p.0 <= 210.0 && p.1 >= 0.0 && p.1 <= 297.0)));
        assert!(s.texts.iter().any(|t| t.2 == "Иванов"));
        assert!(s.texts.iter().any(|t| t.2 == "1:1"));
        // длинное наименование — в две строки
        assert!(s.texts.iter().any(|t| t.2 == "Пересечение"));
        let mut d = SheetDoc::default();
        d.fit_scale((0.0, 0.0), (300.0, 300.0));
        assert_eq!(d.scale, (1.0, 2.0));
        d.fit_scale((0.0, 0.0), (100.0, 100.0));
        assert_eq!(d.scale, (1.0, 1.0));
        d.fit_scale((0.0, 0.0), (20.0, 20.0));
        assert_eq!(d.scale, (1.0, 1.0));
    }
}
