//! Лист чертежа: формат (ГОСТ 2.301), масштаб (ГОСТ 2.302) и графы основной надписи.

use serde::{Deserialize, Serialize};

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
