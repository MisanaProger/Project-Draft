//! Главное окно. Компоновка по образцу Onshape:
//! * сверху — строка меню и панель инструментов из иконок (построения | размер и
//!   ограничения);
//! * слева — дерево построений (объекты и ограничения);
//! * в левом верхнем углу графической области — плавающий диалог активной
//!   операции (параметры, выбранные объекты, ✓ / ✗);
//! * внизу — строка состояния с подсказкой.

use crate::common::*;
use crate::constraints::{self, CKind};
use crate::geom::{Proj, V3};
use crate::icons::{self, Icon};
use crate::measure::{self, MKind, MStep, Measure};
use crate::scene::*;
use crate::view2d::{Click2D, View2D};
use crate::view3d::View3D;
use egui::{Color32, RichText};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

mod actions;
mod clipboard;
mod dialog;
mod form;
mod learning;
mod link;
mod voice;
pub(crate) use link::pct_decode as link_pct_decode;
mod panels;
mod picking;
mod properties;
mod windows;

use form::*;

// ---------------------------------------------------------------------------

/// Логотип Project Draft 64×64, RGBA (иконка окна и значок в строке меню).
pub const LOGO_RGBA: &[u8] = include_bytes!("../assets/logo-64.rgba");
pub const LOGO_SIZE: u32 = 64;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct DgApp {
    scene: Scene,
    settings: Settings,
    view2d: View2D,
    view3d: View3D,
    #[serde(skip)]
    form: Form,
    /// Текстура логотипа для строки меню.
    #[serde(skip)]
    logo: Option<egui::TextureHandle>,
    /// Выбранные объекты (как в Onshape — щелчки добавляют к выбору) и поле,
    /// в котором объект выбран на эпюре.
    #[serde(skip)]
    sel: Vec<(Id, Option<Proj>)>,
    /// Размер, значение которого редактируется прямо на чертеже.
    #[serde(skip)]
    editing: Option<(Id, String)>,
    #[serde(skip)]
    note_rects: Vec<(Id, egui::Rect)>,
    /// Ограничения, с которыми конфликтует последнее отклонённое изменение.
    #[serde(skip)]
    conflicts: Vec<Id>,
    /// Измерения (анализ 3D) — не сохраняются и не показываются на эпюре.
    #[serde(skip)]
    measures: Vec<Measure>,
    #[serde(skip)]
    selected_c: Option<Id>,
    #[serde(skip)]
    json: Option<(String, Option<String>)>,
    #[serde(skip)]
    renaming: Option<(Id, String)>,
    /// Нужно запустить решатель ограничений.
    #[serde(skip)]
    dirty: bool,
    /// Координаты, заданные пользователем (перетаскиванием или вводом).
    #[serde(skip)]
    lock: Option<(Id, [bool; 3])>,
    /// История операций (undo/redo).
    #[serde(skip)]
    history: Option<crate::history::History>,
    /// Меню замены плоскостей (клавиша P): выбранная ось и сторона (0 — базовая
    /// плоскость, 1 — вторая).
    #[serde(skip)]
    plane_menu: Option<(usize, usize)>,
    /// Окно параметров листа.
    #[serde(skip)]
    sheet_win: bool,
    /// Формат запрошенного экспорта: "dxf", "svg" или "pdf".
    #[serde(skip)]
    export_kind: &'static str,
    /// Запрошен снимок в PNG: эпюра (`true`) или 3D-вида.
    #[serde(skip)]
    png_req: Option<bool>,
    /// Готовый снимок (приходит из обработчика снимка экрана) и имя файла.
    #[serde(skip)]
    png_shot: std::sync::Arc<std::sync::Mutex<Option<(egui::ColorImage, &'static str)>>>,
    /// Последние скопированные объекты (для «Правка → Вставить»).
    #[serde(skip)]
    clip: Option<String>,
    /// Пошаговый просмотр построения.
    #[serde(skip)]
    play: Option<Play>,
    /// Текущее задание.
    #[serde(skip)]
    task: Option<TaskState>,
    #[serde(skip)]
    tasks_win: bool,
    /// Вариант для следующего открываемого встроенного задания.
    task_variant: u32,
    /// Последний выбранный инструмент в каждой группе компактной панели.
    #[serde(skip)]
    bar_last: HashMap<&'static str, form::Tool>,
    /// Импортированные и созданные задания (сохраняются).
    custom_tasks: Vec<crate::tasks::TaskFile>,
    #[serde(skip)]
    task_import: Option<(String, Option<(bool, String)>)>,
    #[serde(skip)]
    task_author: Option<learning::Author>,
    /// Окно «Первые шаги».
    #[serde(skip)]
    welcome: bool,
    /// Дерево построений показано (None — по ширине экрана: на телефоне скрыто).
    #[serde(skip)]
    tree_open: Option<bool>,
    /// Во время задания — все инструменты на панели (иначе только нужные для его темы).
    #[serde(skip)]
    task_all_tools: bool,
    /// Набираемый комментарий к шагу пошагового просмотра.
    #[serde(skip)]
    comment_draft: String,
    /// Последнее озвученное пояснение (чтобы не повторять).
    spoken: Option<String>,
}

/// Пошаговый просмотр: сколько шагов (видимых объектов в порядке построения) показано.
struct Play {
    step: usize,
    playing: bool,
    last: f64,
}

/// Откуда задание: встроенное или из «Моих заданий».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskSrc {
    Builtin(usize),
    Custom(usize),
}

impl TaskSrc {
    fn index(self) -> usize {
        match self {
            TaskSrc::Builtin(i) | TaskSrc::Custom(i) => i,
        }
    }
    fn with_index(self, i: usize) -> Self {
        match self {
            TaskSrc::Builtin(_) => TaskSrc::Builtin(i),
            TaskSrc::Custom(_) => TaskSrc::Custom(i),
        }
    }
}

/// Решаемое задание: номер, исходные объекты, итог последней проверки.
struct TaskState {
    src: TaskSrc,
    given: std::collections::HashSet<Id>,
    verdict: Option<Vec<crate::tasks::Verdict>>,
    hint: bool,
    /// Номер варианта встроенного задания (0 — исходный).
    variant: u32,
    /// Пошаговая проверка: шаги решения и сделан ли каждый.
    steps: Option<Vec<(String, Option<bool>)>>,
    /// Вопрос ИИ-репетитору (показан в окне задания).
    tutor: Option<String>,
}

impl Default for DgApp {
    fn default() -> Self {
        Self {
            scene: Scene::demo(),
            settings: Settings::default(),
            view2d: View2D::default(),
            view3d: View3D::default(),
            form: Form::default(),
            logo: None,
            sel: Vec::new(),
            editing: None,
            note_rects: Vec::new(),
            conflicts: Vec::new(),
            measures: Vec::new(),
            selected_c: None,
            json: None,
            renaming: None,
            dirty: true,
            lock: None,
            history: None,
            sheet_win: false,
            export_kind: "dxf",
            png_req: None,
            png_shot: Default::default(),
            clip: None,
            play: None,
            task: None,
            tasks_win: false,
            task_variant: 0,
            bar_last: HashMap::new(),
            custom_tasks: Vec::new(),
            task_import: None,
            task_author: None,
            welcome: false,
            tree_open: None,
            task_all_tools: false,
            comment_draft: String::new(),
            spoken: None,
            plane_menu: None,
        }
    }
}

/// Зарегистрировать поле ввода диалога для перехода Enter / ↑ / ↓.
fn reg(fields: &mut Vec<(egui::Id, bool)>, numeric: bool, r: egui::Response) -> egui::Response {
    fields.push((r.id, numeric));
    underline(&r);
    r
}

/// Нижняя линия поля ввода в диалоге (рамки у полей нет): в фокусе — синяя.
fn underline(r: &egui::Response) {
    let (w, c) = if r.has_focus() {
        (1.5, themed(Color32::from_rgb(33, 118, 220), Color32::from_rgb(110, 170, 240)))
    } else if r.hovered() {
        (1.0, gray(130))
    } else {
        (1.0, gray(190))
    };
    let y = r.rect.bottom() - 0.5;
    r.ctx.layer_painter(r.layer_id).hline(r.rect.x_range(), y, egui::Stroke::new(w, c));
}

fn red() -> Color32 {
    BAD_COLOR
}

fn kind_icon(def: &Def) -> Icon {
    match def {
        Def::Point { .. } => Icon::Point,
        Def::PointLL { .. } => Icon::LineLine,
        Def::PointLP { .. } => Icon::LinePlane,
        Def::Segment { .. } => Icon::Segment,
        Def::Line { .. } => Icon::Line,
        Def::LinePP { .. } => Icon::PlanePlane,
        Def::Plane3P { .. } => Icon::Plane3,
        Def::Circle { .. } | Def::Circle3P { .. } | Def::CircleCPP { .. } => Icon::Circle,
        Def::Arc3P { .. } | Def::ArcC { .. } => Icon::Arc,
        Def::SurfLoft { .. } => Icon::Loft,
        Def::Prism { .. } => Icon::Prism,
        Def::Pyramid { .. } => Icon::Pyramid,
        Def::Unfold { .. } => Icon::Unfold,
        Def::SurfSweep { .. } => Icon::Sweep,
        Def::Spline { .. } => Icon::Spline,
        Def::Bezier { .. } => Icon::Bezier,
        Def::CurveEq { .. } => Icon::CurveEq,
        Def::SurfCyl { .. } | Def::SurfCone { .. } | Def::SurfRuled { .. } => Icon::Ruled,
        Def::SurfRev { .. } | Def::Sphere { .. } | Def::SphereCP { .. } | Def::Ellipsoid { .. } | Def::Torus { .. } => Icon::NonRuled,
        Def::AuxProj { .. } => Icon::AuxPlane,
        Def::PointRot { .. } => Icon::Rotate,
        Def::PointMove { .. } => Icon::Move,
        Def::PointAlign { .. } => Icon::Align,
        Def::TrueLen { .. } => Icon::TrueLen,
        Def::EpLine { .. } => Icon::EpLine,
        Def::Dim { .. } | Def::Note { .. } => Icon::Annot,
        Def::SurfSection { .. } | Def::SectionTrue { .. } => Icon::SurfPlane,
        Def::SurfInter { .. } => Icon::SurfSurf,
        Def::PointLS { .. } => Icon::LineSurf,
        Def::PointSurf { .. } => Icon::PointSurf,
        Def::PointFoot { .. } | Def::LinePerp { .. } | Def::LinePar { .. } => Icon::PerpLine,
        Def::PlaneLine { .. } => Icon::PlaneLines,
        Def::PlaneTangent { .. } | Def::LineNormal { .. } => Icon::Tangent,
        _ => Icon::Plane,
    }
}

fn constraint_icon(k: &CKind) -> Icon {
    match k {
        CKind::Fix { .. } => Icon::Fix,
        CKind::Coincident { .. } => Icon::Coincident,
        CKind::Parallel { .. } => Icon::Parallel,
        CKind::Perp { .. } | CKind::DirPts { perp: true, .. } => Icon::Perp,
        CKind::DirPts { .. } => Icon::Parallel,
        CKind::Horizontal { .. } => Icon::Horizontal,
        CKind::Vertical { .. } => Icon::Vertical,
        CKind::Equal { .. } => Icon::Equal,
        _ => Icon::Dimension,
    }
}

impl DgApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app: DgApp = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        install_fonts(&cc.egui_ctx);
        app.scene.migrate();
        set_dark(app.settings.dark);
        crate::i18n::set_english(app.settings.english);
        apply_theme(&cc.egui_ctx, app.settings.dark);
        app.form.name = app.scene.suggest_name(Kind::Point);
        app.welcome = !app.settings.welcomed;
        app.dirty = true;
        app
    }
}

/// Шрифты: в стандартном шрифте egui буква π похожа на «п», поэтому π берётся
/// из DejaVu Sans (подмножество: π, штрихи ′ ″ ‴, ∥ ⊥ ≡ ∠, стрелки и индексы, которых
/// нет в стандартном шрифте; см. assets/fonts); галочка и крестик —
/// из Font Awesome.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let data = egui::FontData::from_static(include_bytes!("../assets/fonts/pi.ttf")).tweak(egui::FontTweak {
        // метрики DejaVu крупнее — подгоняем высоту строки к основному шрифту
        scale: 0.96,
        ..Default::default()
    });
    fonts.font_data.insert("pi".into(), std::sync::Arc::new(data));
    // ✔ ✓ ✖ ✘ — значки check и xmark из Font Awesome Free (подмножество, SIL OFL)
    let marks = egui::FontData::from_static(include_bytes!("../assets/fonts/marks.ttf")).tweak(egui::FontTweak {
        scale: 0.85,
        y_offset_factor: 0.05,
        ..Default::default()
    });
    fonts.font_data.insert("marks".into(), std::sync::Arc::new(marks));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&fam) {
            list.insert(0, "pi".into());
            list.insert(0, "marks".into());
        }
    }
    ctx.set_fonts(fonts);
}

/// Узкий экран (телефон, узкое окно): дерево построений по умолчанию скрыто,
/// меню прокручивается, окна — по ширине экрана.
pub(crate) fn is_compact(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < 720.0
}

/// Тема интерфейса — та, что выбрана в приложении («Вид → Тёмная тема»), а не тема
/// системы или браузера: иначе egui берёт стиль панелей и кнопок по теме системы,
/// а чертёж и свои элементы — по настройке, и получается смесь светлого с тёмным.
pub(crate) fn apply_theme(ctx: &egui::Context, dark: bool) {
    set_dark(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
}

/// Сохранить текстовый файл: в браузере — скачиванием, в настольной версии —
/// через системный диалог «Сохранить».
fn save_text_file(name: &str, mime: &str, text: &str) -> Result<String, String> {
    save_file(name, mime, text.as_bytes())
}

/// Сохранить файл: в браузере — загрузкой, на компьютере — в выбранное в диалоге место.
fn save_file(name: &str, mime: &str, data: &[u8]) -> Result<String, String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let err = |e: wasm_bindgen::JsValue| format!("{e:?}");
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(data));
        let opts = web_sys::BlobPropertyBag::new();
        opts.set_type(mime);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts).map_err(err)?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(err)?;
        let doc = web_sys::window().and_then(|w| w.document()).ok_or("нет документа")?;
        let a: web_sys::HtmlAnchorElement = doc.create_element("a").map_err(err)?.dyn_into().map_err(|_| "нет ссылки")?;
        a.set_href(&url);
        a.set_download(name);
        a.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(format!("Сохранено в {name} (папка загрузок браузера)"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mime;
        let path = native::save_path(name)?;
        std::fs::write(&path, data).map_err(|e| e.to_string())?;
        Ok(format!("Сохранено в {}", path.display()))
    }
}

/// Системные диалоги настольной версии.
#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Папка, из которой открывали или в которую сохраняли последний раз.
    static LAST_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

    fn remember(p: &Path) {
        if let Some(d) = p.parent() {
            *LAST_DIR.lock().unwrap() = Some(d.to_path_buf());
        }
    }

    fn dialog() -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match LAST_DIR.lock().unwrap().clone().or_else(|| std::env::current_dir().ok()) {
            Some(dir) => d.set_directory(dir),
            None => d,
        }
    }

    /// Описание типа файла для фильтра диалога по расширению.
    fn filter(ext: &str) -> &'static str {
        match ext {
            "json" => "Сцена или задания (JSON)",
            "png" => "Изображение PNG",
            "svg" => "Рисунок SVG",
            "pdf" => "Документ PDF",
            "dxf" => "Чертёж DXF",
            _ => "Файл",
        }
    }

    /// Куда сохранить файл с предложенным именем `name`. При тестах и без
    /// графической среды (`PD_NO_DIALOGS`) — в текущую папку.
    pub fn save_path(name: &str) -> Result<PathBuf, String> {
        if cfg!(test) || std::env::var_os("PD_NO_DIALOGS").is_some() {
            let p = PathBuf::from(name);
            return Ok(std::fs::canonicalize(".").map(|d| d.join(&p)).unwrap_or(p));
        }
        let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("");
        let mut d = dialog().set_title("Сохранить").set_file_name(name);
        if !ext.is_empty() {
            d = d.add_filter(filter(ext), &[ext]);
        }
        let mut p = d.save_file().ok_or_else(|| "сохранение отменено".to_string())?;
        if !ext.is_empty() && p.extension().is_none() {
            p.set_extension(ext);
        }
        remember(&p);
        Ok(p)
    }

    /// Выбрать и прочитать текстовый файл: (имя, текст). `accept` — как у
    /// `<input accept>`: расширения через запятую (`.json,application/json`).
    pub fn open_text(accept: &str) -> Option<Result<(String, String), String>> {
        let exts: Vec<&str> = accept.split(',').filter_map(|a| a.trim().strip_prefix('.')).collect();
        let mut d = dialog().set_title("Открыть");
        if let Some(e) = exts.first() {
            d = d.add_filter(filter(e), &exts);
        }
        let p = d.pick_file()?;
        remember(&p);
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Some(std::fs::read_to_string(&p).map(|t| (name, t)).map_err(|e| format!("{}: {e}", p.display())))
    }
}

/// Изображение в формате PNG (RGBA, 8 бит).
pub(crate) fn encode_png(img: &egui::ColorImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.resolution()[0] as u32, img.resolution()[1] as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        let data: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
        w.write_image_data(&data).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

thread_local! {
    /// Файл, открытый в браузере: (назначение, имя, текст). Чтение идёт асинхронно,
    /// интерфейс забирает результат на следующем кадре.
    static OPENED: std::cell::RefCell<Option<(String, String, String)>> = const { std::cell::RefCell::new(None) };
}

/// Можно ли открыть файл диалогом (в браузере и в настольной версии).
fn can_open_files() -> bool {
    true
}

/// Забрать прочитанный файл, если он есть.
fn take_opened() -> Option<(String, String, String)> {
    OPENED.with(|o| o.borrow_mut().take())
}

/// Открыть текстовый файл через диалог браузера или системы; результат — в `take_opened`.
fn open_text_file(ctx: &egui::Context, kind: &str, accept: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen::closure::Closure;
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
        let Ok(input) = doc.create_element("input").map(|e| e.unchecked_into::<web_sys::HtmlInputElement>()) else { return };
        input.set_type("file");
        input.set_accept(accept);
        let (ctx, kind, inp) = (ctx.clone(), kind.to_string(), input.clone());
        let on_change = Closure::<dyn FnMut()>::new(move || {
            let Some(file) = inp.files().and_then(|f| f.get(0)) else { return };
            let (ctx, kind, name) = (ctx.clone(), kind.clone(), file.name());
            let promise = file.text();
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(v) = wasm_bindgen_futures::JsFuture::from(promise).await
                    && let Some(text) = v.as_string()
                {
                    OPENED.with(|o| *o.borrow_mut() = Some((kind, name, text)));
                    ctx.request_repaint();
                }
            });
        });
        input.set_onchange(Some(on_change.as_ref().unchecked_ref()));
        on_change.forget();
        input.click();
    }
    #[cfg(not(target_arch = "wasm32"))]
    match native::open_text(accept) {
        Some(Ok((name, text))) => {
            OPENED.with(|o| *o.borrow_mut() = Some((kind.to_string(), name, text)));
            ctx.request_repaint();
        }
        Some(Err(e)) => {
            OPENED.with(|o| *o.borrow_mut() = Some(("error".into(), String::new(), format!("Не удалось открыть файл {e}"))));
            ctx.request_repaint();
        }
        None => {}
    }
}

fn o_name(scene: &Scene, id: Id) -> String {
    scene.get(id).map(|o| o.name.clone()).unwrap_or_default()
}

/// Точка прямой, проекция которой ближе всего к указанной точке поля эпюра.
fn point_on_line_from_projection(l: crate::geom::Line3, pr: Proj, uv: (f64, f64)) -> Option<V3> {
    let (pu, pv) = pr.uv(l.p);
    let (du, dv) = pr.uv(l.d);
    let dd = du * du + dv * dv;
    if dd < 1e-12 * l.d.dot(l.d) {
        return None; // прямая проецирующая на это поле
    }
    let t = ((uv.0 - pu) * du + (uv.1 - pv) * dv) / dd;
    Some(l.p + l.d * t)
}

impl eframe::App for DgApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, self);
    }

    /// Автосохранение (в браузере — в localStorage) каждые 5 секунд,
    /// чтобы случайно закрытая вкладка не уносила построение.
    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(5)
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(ui);
    }
}

impl DgApp {
    /// Один кадр приложения (без `eframe::Frame` — так его можно вызвать в тесте).
    fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_external(&ctx);
        if let Some((kind, name, text)) = take_opened() {
            match kind.as_str() {
                "tasks" => self.task_import = Some((text, None)),
                "error" => self.form.message = Some((false, text)),
                _ => match Scene::from_json(&text) {
                    Ok(s) => {
                        self.load_scene(s);
                        self.form.message = Some((true, format!("Открыт файл {name}")));
                    }
                    Err(e) => self.form.message = Some((false, format!("{name}: не удалось прочитать сцену: {e}"))),
                },
            }
        }
        let no_focus = ctx.memory(|m| m.focused().is_none());
        if self.plane_menu.is_some() {
            let geo = self.scene.evaluate();
            self.plane_menu_keys(&ctx, &geo);
        } else if no_focus && self.editing.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::P)) {
            let geo = self.scene.evaluate();
            self.open_plane_menu(&geo);
        }
        if no_focus && self.editing.is_none() && self.plane_menu.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                if let Some(cid) = self.selected_c.take() {
                    self.scene.constraints.retain(|c| c.id != cid);
                    self.dirty = true;
                } else {
                    for (id, _) in std::mem::take(&mut self.sel) {
                        self.delete_object(id);
                    }
                }
            }
            let (copy, cut, pasted) = ctx.input(|i| {
                let (mut c, mut x) = (false, false);
                let mut p = None;
                for e in &i.events {
                    match e {
                        egui::Event::Copy => c = true,
                        egui::Event::Cut => x = true,
                        egui::Event::Paste(t) => p = Some(t.clone()),
                        _ => {}
                    }
                }
                (c, x, p)
            });
            if copy || cut {
                self.copy_sel(&ctx);
            }
            if cut {
                for (id, _) in std::mem::take(&mut self.sel) {
                    self.delete_object(id);
                }
            }
            if let Some(t) = pasted {
                self.paste_text(&t);
            }
            let (redo, undo) = ctx.input_mut(|i| {
                let r = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
                (r, i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
            });
            if undo {
                self.undo();
            }
            if redo {
                self.redo();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                match self.form.tool {
                    Tool::Spline | Tool::Bezier | Tool::CurveEq | Tool::Loft => self.create_object(),
                    Tool::Sweep if self.form.slots.len() >= 2 => self.create_object(),
                    Tool::Align if self.form.slots.len() >= self.form.slot_spec().len() => self.create_object(),
                    Tool::Dimension => self.advance_constraint(true),
                    _ => {}
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.conflicts.clear();
                if self.form.busy() {
                    self.form.reset_input();
                } else if self.form.tool != Tool::Select {
                    self.set_tool(Tool::Select);
                } else {
                    self.sel.clear();
                    self.selected_c = None;
                }
            }
        }

        // решатель ограничений
        if self.dirty {
            let locks: Vec<_> = self.lock.into_iter().collect();
            constraints::solve(&mut self.scene, &locks);
            self.dirty = false;
            if self.view2d.dragging().is_none() {
                self.lock = None;
            }
        }

        if self.form.aux_base.is_some_and(|b| self.scene.get(b).is_none_or(|o| o.def.kind() != Kind::Aux)) {
            self.form.aux_base = None;
        }

        // история: снимок после завершённого изменения
        {
            let now = ctx.input(|i| i.time);
            let pressed = ctx.input(|i| i.pointer.any_down()) || self.view2d.busy();
            let typing = ctx.memory(|m| m.focused().is_some()) || self.editing.is_some();
            let scene = &self.scene;
            let h = self.history.get_or_insert_with(|| crate::history::History::new(scene));
            if h.track(scene, now, !typing, pressed) {
                ctx.request_repaint_after(std::time::Duration::from_millis(1100));
            }
        }

        let geo = self.scene.evaluate();

        // узкий экран (телефон): дерево скрыто, меню прокручивается, подсказки короче
        let compact = is_compact(&ctx);
        egui::Panel::top("menu").frame(egui::Frame::new().fill(gray(238)).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            if compact {
                egui::ScrollArea::horizontal().id_salt("menu_scroll").show(ui, |ui| self.menu_bar(ui, &geo));
            } else {
                self.menu_bar(ui, &geo);
            }
        });
        egui::Panel::top("toolbar")
            .frame(egui::Frame::new().fill(gray(250)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(gray(238)).inner_margin(egui::Margin::symmetric(8, 3))).show(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    icons::small(ui, self.form.tool.icon());
                    ui.label(RichText::new(self.form.tool.title()).strong());
                    if !compact {
                        ui.label(
                            RichText::new(self.status_hint())
                                .color(themed(Color32::from_rgb(40, 90, 160), Color32::from_rgb(130, 180, 240))),
                        );
                    }
                    if let Some((good, msg)) = &self.form.message
                        && (self.form.tool.dialogless() || self.form.tool == Tool::Select)
                    {
                        ui.separator();
                        ui.colored_label(if *good { OK_COLOR } else { red() }, msg);
                    }
                });
            },
        );
        if self.play.is_some() {
            egui::Panel::bottom("play")
                .frame(egui::Frame::new().fill(gray(246)).inner_margin(egui::Margin::symmetric(8, 4)))
                .show(ui, |ui| self.play_panel(ui));
        }
        let mut tree_open = self.tree_open.unwrap_or(!compact);
        let tree_max = if compact { (ctx.content_rect().width() * 0.8).max(170.0) } else { 600.0 };
        egui::Panel::left("tree").resizable(true).default_size(250.0).min_size(170.0).max_size(tree_max).show_collapsible(
            ui,
            &mut tree_open,
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.feature_tree(ui, &geo));
            },
        );
        if tree_open != self.tree_open.unwrap_or(!compact) {
            self.tree_open = Some(tree_open);
        }

        let geo = self.scene.evaluate();
        let bx = work_box(&geo);
        let overlay = self.overlay(&geo, &bx);
        let (play_hidden, play_cur) = self.play_hidden();
        let hl = match (&self.play, play_cur) {
            (Some(_), Some(c)) => vec![c],
            (Some(_), None) => vec![],
            _ => self.highlighted(),
        };
        let mut dialog_anchor = egui::Pos2::ZERO;

        egui::CentralPanel::no_frame().show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            dialog_anchor = rect.min + egui::vec2(10.0, 30.0);
            // разделитель между эпюром и 3D перетаскивается мышью
            let horiz = rect.width() >= rect.height() * 1.1;
            let total = if horiz { rect.width() } else { rect.height() };
            let min = 140.0f32.min(total / 2.0);
            let split = self.settings.split.clamp(0.0, 1.0);
            let start = if horiz { rect.min.x } else { rect.min.y };
            let mid = (start + total * split).clamp(start + min, start + total - min);
            let bar = if horiz {
                egui::Rect::from_min_max(egui::pos2(mid - 3.0, rect.min.y), egui::pos2(mid + 3.0, rect.max.y))
            } else {
                egui::Rect::from_min_max(egui::pos2(rect.min.x, mid - 3.0), egui::pos2(rect.max.x, mid + 3.0))
            };
            let (r2d, r3d) = if horiz {
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(mid - 1.0, rect.max.y)),
                    egui::Rect::from_min_max(egui::pos2(mid + 1.0, rect.min.y), rect.max),
                )
            } else {
                (
                    egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, mid - 1.0)),
                    egui::Rect::from_min_max(egui::pos2(rect.min.x, mid + 1.0), rect.max),
                )
            };
            ui.painter().rect_filled(rect, 0.0, gray(180));
            if let Some(is2d) = self.png_req.take() {
                let (r, name) = if is2d { (r2d, "epure.png") } else { (r3d, "view3d.png") };
                let (slot, ppp, c) = (self.png_shot.clone(), ctx.pixels_per_point(), ctx.clone());
                ctx.request_screenshot(move |img| {
                    if let Ok(mut s) = slot.lock() {
                        *s = Some((img.region(&r, Some(ppp)), name));
                    }
                    c.request_repaint();
                });
            }
            // пошаговый просмотр: ещё не построенное временно скрыто
            for id in &play_hidden {
                if let Some(o) = self.scene.get_mut(*id) {
                    o.visible = false;
                }
            }
            let out2 = self.view2d.show(ui, r2d, &mut self.scene, &geo, &bx, &self.settings, &hl, &overlay);
            let annos: Vec<measure::MResult> = self.measures.iter().filter_map(|m| measure::eval(m, &self.scene, &geo, &bx)).collect();
            let p3 = self.view3d.show(ui, r3d, &self.scene, &geo, &bx, &self.settings, &hl, &annos);
            for id in &play_hidden {
                if let Some(o) = self.scene.get_mut(*id) {
                    o.visible = true;
                }
            }
            // разделитель — после видов, чтобы перехватывать мышь у их краёв
            let sresp = ui.interact(bar, ui.scope_id().with("view_split"), egui::Sense::drag());
            if sresp.hovered() || sresp.dragged() {
                ctx.set_cursor_icon(if horiz { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                ui.painter().rect_filled(
                    bar.shrink2(egui::vec2(if horiz { 1.0 } else { 0.0 }, if horiz { 0.0 } else { 1.0 })),
                    0.0,
                    with_alpha(SELECT_COLOR, 120),
                );
            }
            if sresp.dragged()
                && let Some(pos) = sresp.interact_pointer_pos()
            {
                let v = if horiz { pos.x } else { pos.y };
                self.settings.split = ((v - start) / total).clamp(min / total, 1.0 - min / total);
            }
            if sresp.double_clicked() {
                self.settings.split = 0.5;
            }
            if let Some((id, pr)) = out2.moved {
                let mask = match pr {
                    Proj::H => [true, true, false],
                    Proj::V => [true, false, true],
                    Proj::W => [false, true, true],
                };
                self.lock = Some((id, mask));
                self.dirty = true;
            }
            if out2.axis_moved {
                self.dirty = true;
            }
            self.note_rects = out2.note_rects;
            if let Some(cid) = out2.note_double {
                self.start_edit(cid);
            } else if let Some(cid) = out2.note_click {
                self.selected_c = Some(cid);
                self.sel.clear();
            } else if let Some(c) = out2.click {
                self.handle_click_2d(c, &geo);
            } else if let Some(p) = p3 {
                self.handle_pick(p, None);
            }
        });

        let shot = self.png_shot.lock().ok().and_then(|mut s| s.take());
        if let Some((img, name)) = shot {
            self.form.message = Some(match encode_png(&img).and_then(|b| save_file(name, "image/png", &b)) {
                Ok(m) => (true, m),
                Err(e) => (false, format!("Не удалось сохранить PNG: {e}")),
            });
        }

        // экспорт: снимок эпюра сделан при отрисовке
        let cap = match self.view2d.captured.take() {
            Some(c) => Some((c, "epure")),
            None => self.view3d.captured.take().map(|c| (c, "axonometry")),
        };
        if let Some((cap, base)) = cap {
            let (text, ext, mime) = match self.export_kind {
                "svg" => (crate::export::to_svg(&cap), "svg", "image/svg+xml"),
                "pdf" => (crate::export::to_pdf(&cap), "pdf", "application/pdf"),
                _ => (crate::dxf::to_dxf(&cap), "dxf", "application/dxf"),
            };
            let name = &format!("{base}.{ext}");
            self.form.message = Some(match save_text_file(name, mime, &text) {
                Ok(m) => (true, m),
                Err(e) => (false, format!("Не удалось сохранить {}: {e}", self.export_kind.to_uppercase())),
            });
        }

        let geo = self.scene.evaluate();
        self.dialog(&ctx, dialog_anchor, &geo);
        self.plane_menu_window(&ctx, dialog_anchor + egui::vec2(0.0, 0.0), &geo);
        self.dim_editor(&ctx);
        if self.dirty {
            ctx.request_repaint();
        }
        self.rename_window(&ctx);
        self.json_window(&ctx);
        self.sheet_window(&ctx);
        self.tasks_window(&ctx);
        self.welcome_window(&ctx);
    }
}

/// Уравнение плоскости в виде «a·x + b·y + c·z = d» с нормалью, приведённой к
/// удобному масштабу (наибольший коэффициент по модулю = 1).
fn plane_equation(pl: &crate::geom::Plane3) -> String {
    let n = pl.n;
    let k = n.x.abs().max(n.y.abs()).max(n.z.abs());
    let (a, b, c, d) = (n.x / k, n.y / k, n.z / k, pl.d / k);
    let mut out = String::new();
    for (coef, var) in [(a, "x"), (b, "y"), (c, "z")] {
        if coef.abs() < 1e-9 {
            continue;
        }
        let sign = if coef < 0.0 {
            "−"
        } else if out.is_empty() {
            ""
        } else {
            "+"
        };
        let mag = coef.abs();
        let m = if (mag - 1.0).abs() < 1e-9 { String::new() } else { format!("{}·", fmt(mag)) };
        if out.is_empty() {
            out.push_str(&format!("{sign}{m}{var}"));
        } else {
            out.push_str(&format!(" {sign} {m}{var}"));
        }
    }
    format!("{out} = {}", fmt(d))
}

#[cfg(test)]
mod tests;
