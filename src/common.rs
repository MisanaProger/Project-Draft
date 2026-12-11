//! Общие для обоих видов настройки и вспомогательные функции.

use crate::geom::{Aabb, V3};
use crate::scene::{Geo, Id};
use egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Показывать профильную плоскость проекций π3.
    pub show_p3: bool,
    /// Линии связи на эпюре.
    pub show_links: bool,
    /// Следы плоскостей.
    pub show_traces: bool,
    /// Штриховка фигур сечения (ГОСТ 2.306): сечения поверхностей плоскостью и их
    /// натуральная величина.
    pub hatch: bool,
    /// Проекции объектов на плоскости π1/π2/π3 в 3D-виде.
    pub show_3d_projections: bool,
    /// Подписи.
    pub show_labels: bool,
    /// Сетка на эпюре.
    pub show_grid: bool,
    /// Шаг привязки при перетаскивании точек (0 — без привязки).
    pub snap: f64,
    /// Показывать невидимые участки линий в 3D пунктиром/бледно.
    pub show_hidden: bool,
    /// Значки ограничений на чертеже.
    pub show_constraints: bool,
    /// Образующие линейчатых поверхностей.
    pub show_generators: bool,
    /// Видимость на эпюре: плоские фигуры и поверхности непрозрачны, закрытое — штрихом.
    pub show_visibility: bool,
    /// Конкурирующие точки для двух выбранных прямых.
    pub show_competing: bool,
    /// Режим листа: чертёж на формате с рамкой и основной надписью, линии и
    /// шрифт по ГОСТ, в масштабе листа.
    pub sheet_mode: bool,
    /// На листе — цвета объектов (иначе всё чёрным).
    pub sheet_color: bool,
    /// Все инструменты на панели по отдельности (иначе — группами со списком).
    pub full_toolbar: bool,
    /// Тёмная тема.
    #[serde(default)]
    pub dark: bool,
    /// Английский интерфейс (перевод частичный).
    pub english: bool,
    /// Доля эпюра в рабочей области (остальное — 3D); 0 — 3D на всё поле, 1 — эпюр.
    pub split: f32,
    /// Имя автора комментариев к шагам.
    pub author: String,
    /// Озвучивать пояснения пошагового просмотра (синтез речи браузера).
    pub voice: bool,
    /// Голос озвучки (имя голоса браузера; пусто — лучший русский).
    pub voice_name: String,
    /// Скорость речи (1 — обычная).
    pub voice_rate: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_p3: false,
            show_links: true,
            show_traces: true,
            hatch: true,
            show_3d_projections: true,
            show_labels: true,
            show_grid: false,
            snap: 1.0,
            show_hidden: true,
            show_constraints: true,
            show_generators: true,
            show_visibility: true,
            show_competing: true,
            sheet_mode: false,
            sheet_color: false,
            full_toolbar: false,
            dark: false,
            english: false,
            split: 0.5,
            author: String::new(),
            voice: false,
            voice_name: String::new(),
            voice_rate: 1.0,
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

pub fn color(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Нижний индекс: "A" + 1 → "A₁".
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

// --- тема оформления: светлая / тёмная
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_dark(d: bool) {
    DARK.store(d, std::sync::atomic::Ordering::Relaxed);
}
pub fn is_dark() -> bool {
    DARK.load(std::sync::atomic::Ordering::Relaxed)
}
/// Цвет в зависимости от темы.
pub fn themed(light: Color32, dark: Color32) -> Color32 {
    if is_dark() { dark } else { light }
}
/// Оттенок серого, заданный для светлой темы; в тёмной — «вывернутый».
pub fn gray(v: u8) -> Color32 {
    if is_dark() { Color32::from_gray((275 - v as i32).clamp(20, 225) as u8) } else { Color32::from_gray(v) }
}
pub fn axis_color() -> Color32 {
    gray(40)
}
pub fn link_color() -> Color32 {
    gray(120)
}
pub fn bg_color() -> Color32 {
    themed(Color32::from_rgb(252, 252, 248), Color32::from_rgb(30, 32, 36))
}
pub const SELECT_COLOR: Color32 = Color32::from_rgb(255, 170, 0);

/// Подпись ограничения на чертеже.
pub struct Note {
    /// Ограничение, к которому относится подпись.
    pub cid: crate::scene::Id,
    pub at: crate::geom::V3,
    /// Поле эпюра, в котором показывается подпись.
    pub proj: crate::geom::Proj,
    pub text: String,
    pub ok: bool,
    pub selected: bool,
}

/// Дополнительные элементы, рисуемые поверх видов.
#[derive(Default)]
pub struct Overlay {
    /// Первая точка новой оси дополнительной плоскости проекций.
    /// (точка эпюра в единицах длины от O, ось y вниз)
    pub aux_first: Option<(f64, f64)>,
    /// Первая указанная проекция строящейся точки: (поле, координаты в поле).
    pub pending: Option<(crate::geom::Proj, f64, f64)>,
    /// Подсвеченная ось перехода (точка эпюра и направление), при построении точки.
    pub hl_axis: Option<((f64, f64), (f64, f64))>,
    /// Первая проекция точки в паре с доп. плоскостью: точка эпюра и направление линии связи.
    pub pending_link: Option<((f64, f64), (f64, f64))>,
    pub notes: Vec<Note>,
    /// Подсказка-курсор: инструмент ждёт щелчка.
    pub placing: bool,
    /// Начальная точка строящегося отрезка/прямой: «резиновая нить» к курсору.
    pub rubber: Option<crate::geom::V3>,
    /// Подсвеченные плоскости (меню замены плоскостей): плоскость и выбрана ли она.
    pub hl_planes: Vec<(HlPlane, bool)>,
    /// Предпросмотр вращения: рамка плоскости вращения, центр, точка, угол (°).
    pub rot_preview: Vec<(crate::scene::Frame, crate::geom::V3, crate::geom::V3, f64)>,
    /// Начало строящейся линии построения (точка эпюра).
    pub ep_first: Option<(f64, f64)>,
}

/// Плоскость проекций, проекции на которую подсвечиваются.
#[derive(Clone, Copy, Debug)]
pub enum HlPlane {
    Main(crate::geom::Proj),
    Aux(crate::scene::Frame),
}

/// Цвет измерений (анализ 3D).
pub const MEASURE_COLOR: Color32 = Color32::from_rgb(130, 60, 190);
pub const OK_COLOR: Color32 = Color32::from_rgb(30, 120, 60);
pub const BAD_COLOR: Color32 = Color32::from_rgb(210, 40, 40);

/// Плашка с подписью ограничения. Сдвигается вниз, пока не перестанет
/// перекрывать уже размещённые плашки (`placed`).
pub fn note_label(painter: &egui::Painter, pos: egui::Pos2, n: &Note, placed: &mut Vec<egui::Rect>) -> egui::Rect {
    let col = if n.ok { OK_COLOR } else { BAD_COLOR };
    let galley = painter.layout_no_wrap(n.text.clone(), egui::FontId::proportional(12.0), col);
    let mut pos = pos;
    let mut rect = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(4.0, 1.0));
    for _ in 0..12 {
        match placed.iter().find(|r| r.intersects(rect)) {
            Some(r) => {
                let dy = r.bottom() - rect.top() + 2.0;
                pos.y += dy;
                rect = rect.translate(egui::vec2(0.0, dy));
            }
            None => break,
        }
    }
    placed.push(rect);
    let fill = if n.selected {
        with_alpha(SELECT_COLOR, 200)
    } else {
        themed(Color32::from_rgba_unmultiplied(255, 255, 255, 225), Color32::from_rgba_unmultiplied(40, 42, 48, 230))
    };
    painter.rect_filled(rect, 3.0, fill);
    painter.rect_stroke(rect, 3.0, egui::Stroke::new(1.0, col), egui::StrokeKind::Inside);
    painter.galley(pos, galley, col);
    rect
}
