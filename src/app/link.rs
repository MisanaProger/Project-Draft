//! Управление приложением извне: адрес страницы и JavaScript-интерфейс.
//!
//! Фрагмент адреса (после `#`) открывает сцену:
//! - `#example=hw1` … `hw5` — учебный пример к задаче домашнего задания;
//! - `#demo=<имя>` — встроенный пример (`DEMOS`);
//! - `#scene=<JSON>` — сцена в формате файла `.json` (в URL-кодировке);
//! - `#draw=<запись>` — сцена в короткой записи для ссылок (`A(1,2,3);d=seg(A,B)…`,
//!   см. `crate::draw`) — её удобно писать ИИ-агенту прямо в адресе;
//! - `#tasks=<JSON>` — задания (открывается окно импорта заданий);
//! - добавка `&play` — открыть сцену в пошаговом просмотре;
//! - `axo=iso|dim|persp` (или добавка `&axo=…`) — 3D-вид: изометрия, диметрия
//!   (ГОСТ 2.317) или перспектива.
//!
//! В браузере также доступен объект `window.projectDraft`:
//! `getScene()` → JSON текущей сцены, `setScene(json)`, `loadTasks(json)`,
//! `open(fragment)` — то же, что адрес `#…`, `addComment(шаг, текст, автор)` и
//! `getComments()` — комментарии к шагам, `getLink()` — ссылка на текущую сцену,
//! `getTaskReport()` — отчёт о решении открытого задания (как у `pd-check check`),
//! `help` — ссылка на описание.
//! Это интерфейс для ИИ-агентов и скриптов (см. llms.txt).
//! Настольная версия принимает фрагмент или путь к .json первым аргументом.

use super::*;

/// Встроенный пример: имя для `#demo=…` и построитель.
pub type Demo = (&'static str, fn() -> Scene);

/// Встроенные примеры по именам для `#demo=…`.
pub const DEMOS: [Demo; 12] = [
    ("line-plane", Scene::demo),
    ("constraints", Scene::demo_constraints),
    ("surfaces", Scene::demo_surfaces),
    ("aux", Scene::demo_aux),
    ("loft", Scene::demo_loft),
    ("sections", Scene::demo_sections),
    ("mediators", Scene::demo_mediators),
    ("mediators2", Scene::demo_mediators2),
    ("mediators3", Scene::demo_mediators3),
    ("poly", Scene::demo_poly),
    ("lines", Scene::demo_lines),
    ("move", Scene::demo_move),
];

/// Что открыть по ссылке.
pub enum Link {
    /// Сцена, открыть ли пошаговый просмотр, что открыто (для сообщения).
    Scene(Box<Scene>, bool, String),
    /// Текст заданий для окна импорта.
    Tasks(String),
    /// Встроенное задание (номер в `TASKS`) и вариант: `#task=line-plane&v=5`.
    Task(usize, u32),
    /// Ошибка разбора.
    Bad(String),
    /// Вид 3D (`axo=iso|dim|persp`) и, возможно, ещё ссылка.
    View(crate::view3d::Axo, Option<Box<Link>>),
    /// Язык интерфейса (`lang=en|ru`; `true` — английский) и, возможно, ещё ссылка.
    Lang(bool, Option<Box<Link>>),
}

/// Адрес страницы приложения (без `#…`): в браузере — текущий, в настольной версии — сайт.
pub fn page_url() -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(l) = web_sys::window().map(|w| w.location())
        && let (Ok(o), Ok(p)) = (l.origin(), l.pathname())
    {
        return format!("{o}{p}");
    }
    "https://misanaproger.github.io/Project-Draft/".into()
}

/// Раскодировать %XX (UTF-8).
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Выделить из фрагмента параметр `key=…` (в начале или после `&`): значение и остаток.
fn take_param(f: &str, key: &str) -> Option<(String, String)> {
    let pat = format!("{key}=");
    let i = f.match_indices(&pat).map(|(i, _)| i).find(|&i| i == 0 || f[..i].ends_with('&'))?;
    let rest = &f[i + pat.len()..];
    let (val, tail) = rest.split_once('&').unwrap_or((rest, ""));
    let head = f[..i].trim_end_matches('&');
    let other = if tail.is_empty() {
        head.to_string()
    } else if head.is_empty() {
        tail.to_string()
    } else {
        format!("{head}&{tail}")
    };
    Some((val.to_string(), other))
}

/// Разобрать фрагмент адреса (без `#`).
pub fn parse(fragment: &str) -> Option<Link> {
    let f = fragment.trim_start_matches('#').trim();
    if f.is_empty() {
        return None;
    }
    // вид 3D: `axo=…`, язык: `lang=en|ru` — отдельно или добавкой `&…`
    if let Some((val, other)) = take_param(f, "axo") {
        let axo = match val.as_str() {
            "iso" => crate::view3d::Axo::Iso,
            "dim" => crate::view3d::Axo::Dim,
            "persp" => crate::view3d::Axo::Persp,
            _ => return Some(Link::Bad(format!("нет вида 3D «{val}» (iso, dim, persp)"))),
        };
        return Some(Link::View(axo, parse(&other).map(Box::new)));
    }
    if let Some((val, other)) = take_param(f, "lang") {
        return Some(Link::Lang(val == "en", parse(&other).map(Box::new)));
    }
    let (body, play) = match f.strip_suffix("&play") {
        Some(b) => (b, true),
        None => (f, false),
    };
    let (key, val) = body.split_once('=').unwrap_or((body, ""));
    Some(match key {
        "example" => match crate::homework::EXAMPLES.iter().find(|e| e.id == val) {
            // учебные примеры всегда открываются пошагово
            Some(e) => Link::Scene(Box::new((e.build)()), true, e.title.to_string()),
            None => Link::Bad(format!("нет учебного примера «{val}»")),
        },
        "demo" => match DEMOS.iter().find(|d| d.0 == val) {
            Some(d) => Link::Scene(Box::new((d.1)()), play, format!("пример {val}")),
            None => Link::Bad(format!("нет примера «{val}»")),
        },
        "scene" => match Scene::from_json(&pct_decode(val)) {
            Ok(s) => Link::Scene(Box::new(s), play, "сцена из ссылки".into()),
            Err(e) => Link::Bad(format!("сцена из ссылки не прочитана: {e}")),
        },
        "draw" | "d" => match crate::draw::parse(val) {
            Ok(s) => Link::Scene(Box::new(s), play, "построение из ссылки".into()),
            Err(e) => Link::Bad(format!("ссылка #draw: {e}")),
        },
        "tasks" => Link::Tasks(pct_decode(val)),
        "task" => {
            let (id, rest) = val.split_once('&').unwrap_or((val, ""));
            let v = rest.split('&').find_map(|p| p.strip_prefix("v=").or_else(|| p.strip_prefix("variant="))).unwrap_or("0");
            match (crate::tasks::TASKS.iter().position(|t| t.id == id), v.parse::<u32>()) {
                (Some(i), Ok(v)) => Link::Task(i, v),
                (None, _) => Link::Bad(format!("нет задания «{id}»")),
                (_, Err(_)) => Link::Bad(format!("номер варианта — целое число, а не «{v}»")),
            }
        }
        _ => return None,
    })
}

/// Добавить комментарий к шагу `target` (номер шага: 0 — условие; или имя объекта).
/// Возвращает описание шага для сообщения.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn add_comment(scene: &mut Scene, target: &str, text: &str, author: &str, ai: bool) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("пустой комментарий".into());
    }
    let step = scene.step_by_label(target)?;
    let what = match step.and_then(|id| scene.get(id)) {
        Some(o) => format!("шаг «{}»", o.name),
        None => "условие".to_string(),
    };
    let c = Comment { author: author.trim().to_string(), text: text.to_string(), ai, time: now_iso() };
    scene.comments_mut(step).ok_or("шаг не найден")?.push(c);
    Ok(what)
}

/// Все комментарии сцены списком: номер шага (0 — условие, null — скрытый объект),
/// имя объекта, автор, текст, признак ИИ, время.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn comments_json(scene: &Scene) -> serde_json::Value {
    let steps = scene.steps();
    let row = |step: Option<usize>, obj: Option<&str>, c: &Comment| serde_json::json!({ "step": step, "object": obj, "author": c.author, "text": c.text, "ai": c.ai, "time": c.time });
    let mut out: Vec<serde_json::Value> = scene.comments.iter().map(|c| row(Some(0), None, c)).collect();
    for o in &scene.objects {
        let k = steps.iter().position(|id| *id == o.id).map(|i| i + 1);
        out.extend(o.comments.iter().map(|c| row(k, Some(&o.name), c)));
    }
    serde_json::Value::Array(out)
}

impl DgApp {
    pub(super) fn open_link(&mut self, ctx: &egui::Context, link: Link) {
        match link {
            Link::Scene(s, play, what) => {
                self.load_scene(*s);
                self.play = play.then(|| Play { step: 0, playing: false, last: ctx.input(|i| i.time) });
                self.form.message = Some((true, format!("Открыто: {what}")));
            }
            Link::Tasks(text) => {
                self.task_import = Some((text, None));
                self.tasks_win = true;
            }
            Link::Task(i, v) => {
                self.task_variant = v;
                self.start_task(TaskSrc::Builtin(i));
                self.welcome = false;
                self.form.message = Some((true, format!("Открыто задание «{}»", crate::tasks::TASKS[i].title)));
            }
            Link::Bad(e) => self.form.message = Some((false, e)),
            Link::View(axo, rest) => {
                if let Some(l) = rest {
                    self.open_link(ctx, *l);
                }
                self.view3d.axo = axo;
            }
            Link::Lang(en, rest) => {
                self.settings.english = en;
                crate::i18n::set_english(en);
                if let Some(l) = rest {
                    self.open_link(ctx, *l);
                }
            }
        }
    }

    /// Проверить адрес страницы и запросы JavaScript-интерфейса (в браузере).
    pub(super) fn poll_external(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            web::install(ctx);
            if let Some(h) = web::changed_hash()
                && let Some(link) = parse(&h)
            {
                self.open_link(ctx, link);
            }
            for r in web::take_requests() {
                match r {
                    web::Req::Open(f) => {
                        if let Some(link) = parse(&f) {
                            self.open_link(ctx, link);
                        }
                    }
                    web::Req::Comment { target, text, author } => {
                        let author = if author.trim().is_empty() { "ИИ-агент".to_string() } else { author };
                        match add_comment(&mut self.scene, &target, &text, &author, true) {
                            Ok(what) => {
                                self.dirty = true;
                                self.form.message = Some((true, format!("{author}: комментарий — {what}")));
                            }
                            Err(e) => self.form.message = Some((false, format!("Комментарий не добавлен: {e}"))),
                        }
                    }
                }
            }
            web::publish_scene(ctx, &self.scene, || self.task_report().map_or_else(|| "null".into(), |r| r.to_string()));
        }
        // настольная версия: первый аргумент командной строки — фрагмент
        // (`example=hw1`, `demo=aux&play`) или путь к файлу сцены .json
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::atomic::{AtomicBool, Ordering};
            static DONE: AtomicBool = AtomicBool::new(false);
            if DONE.swap(true, Ordering::Relaxed) {
                return;
            }
            let Some(arg) = std::env::args().nth(1) else { return };
            let link = if arg.ends_with(".json") {
                match std::fs::read_to_string(&arg) {
                    Ok(text) => parse(&format!("scene={text}")),
                    Err(e) => Some(Link::Bad(format!("{arg}: {e}"))),
                }
            } else {
                parse(&arg)
            };
            if let Some(link) = link {
                self.open_link(ctx, link);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Scene;
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    thread_local! {
        static INSTALLED: RefCell<bool> = const { RefCell::new(false) };
        static LAST_HASH: RefCell<String> = const { RefCell::new(String::new()) };
        static REQUEST: RefCell<Vec<Req>> = const { RefCell::new(Vec::new()) };
        /// Время обновления, JSON сцены, JSON комментариев, отчёт о решении задания.
        static SCENE: RefCell<(f64, String, String, String)> =
            const { RefCell::new((-1.0, String::new(), String::new(), String::new())) };
    }

    /// Запрос из JavaScript, выполняемый в следующем кадре.
    pub enum Req {
        Open(String),
        Comment { target: String, text: String, author: String },
    }

    fn push(r: Req, ctx: &egui::Context) {
        REQUEST.with(|q| q.borrow_mut().push(r));
        // getScene() сразу после изменения должен вернуть новую сцену
        SCENE.with(|c| c.borrow_mut().0 = -1.0);
        ctx.request_repaint();
    }

    /// Новый фрагмент адреса (если изменился с прошлого кадра).
    pub fn changed_hash() -> Option<String> {
        let h = web_sys::window()?.location().hash().ok()?;
        LAST_HASH.with(|l| {
            let mut l = l.borrow_mut();
            (*l != h).then(|| {
                *l = h.clone();
                h
            })
        })
    }

    pub fn take_requests() -> Vec<Req> {
        REQUEST.with(|r| std::mem::take(&mut *r.borrow_mut()))
    }

    /// Обновлять JSON сцены для `getScene()` не чаще двух раз в секунду.
    pub fn publish_scene(ctx: &egui::Context, s: &Scene, report: impl FnOnce() -> String) {
        let now = ctx.input(|i| i.time);
        SCENE.with(|c| {
            let mut c = c.borrow_mut();
            if now - c.0 >= 0.5 || c.0 < 0.0 {
                *c = (now, serde_json::to_string(s).unwrap_or_default(), super::comments_json(s).to_string(), report());
            }
        });
    }

    /// Создать `window.projectDraft` (один раз).
    pub fn install(ctx: &egui::Context) {
        if INSTALLED.with(|i| std::mem::replace(&mut *i.borrow_mut(), true)) {
            return;
        }
        let Some(win) = web_sys::window() else { return };
        let api = js_sys::Object::new();
        let set = |k: &str, v: JsValue| {
            let _ = js_sys::Reflect::set(&api, &JsValue::from_str(k), &v);
        };
        let get = Closure::<dyn Fn() -> String>::new(|| SCENE.with(|c| c.borrow().1.clone()));
        set("getScene", get.into_js_value());
        let request = |prefix: &'static str, ctx: egui::Context| {
            Closure::<dyn Fn(String)>::new(move |text: String| {
                let f = if prefix.is_empty() { text } else { format!("{prefix}={}", text) };
                push(Req::Open(f), &ctx);
            })
            .into_js_value()
        };
        let comments = Closure::<dyn Fn() -> String>::new(|| SCENE.with(|c| c.borrow().2.clone()));
        set("getComments", comments.into_js_value());
        // getTaskReport() → отчёт о решении текущего задания (JSON) или null
        let report = Closure::<dyn Fn() -> String>::new(|| SCENE.with(|c| c.borrow().3.clone()));
        set("getTaskReport", report.into_js_value());
        // getLink() → адрес этой страницы с текущей сценой (#scene=…), чтобы поделиться
        let link = Closure::<dyn Fn() -> String>::new(|| {
            let json = SCENE.with(|c| c.borrow().1.clone());
            let base = web_sys::window()
                .and_then(|w| {
                    let l = w.location();
                    Some(format!("{}{}", l.origin().ok()?, l.pathname().ok()?))
                })
                .unwrap_or_default();
            format!("{base}#scene={}", String::from(js_sys::encode_uri_component(&json)))
        });
        set("getLink", link.into_js_value());
        let c2 = ctx.clone();
        // addComment(шаг, текст, автор?): шаг — номер (0 — условие) или имя объекта
        let add = Closure::<dyn Fn(JsValue, String, Option<String>)>::new(move |target: JsValue, text: String, author: Option<String>| {
            let target = match target.as_f64() {
                Some(k) => format!("{}", k.max(0.0).round() as u64),
                None => target.as_string().unwrap_or_default(),
            };
            push(Req::Comment { target, text, author: author.unwrap_or_default() }, &c2);
        });
        set("addComment", add.into_js_value());
        set("setScene", request("scene", ctx.clone()));
        set("loadTasks", request("tasks", ctx.clone()));
        set("open", request("", ctx.clone()));
        set("help", JsValue::from_str("llms.txt — описание приложения, формата сцены и заданий для ИИ-агентов"));
        let _ = js_sys::Reflect::set(&win, &JsValue::from_str("projectDraft"), &api);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert!(matches!(parse("#example=hw3"), Some(Link::Scene(_, true, _))));
        assert!(matches!(parse("demo=poly&play"), Some(Link::Scene(_, true, _))));
        assert!(matches!(parse("demo=aux"), Some(Link::Scene(_, false, _))));
        assert!(
            matches!(parse("demo=move&axo=iso"), Some(Link::View(crate::view3d::Axo::Iso, Some(l))) if matches!(*l, Link::Scene(_, false, _)))
        );
        assert!(
            matches!(parse("demo=poly&axo=dim&play"), Some(Link::View(crate::view3d::Axo::Dim, Some(l))) if matches!(*l, Link::Scene(_, true, _)))
        );
        assert!(matches!(parse("axo=persp"), Some(Link::View(crate::view3d::Axo::Persp, None))));
        assert!(matches!(parse("demo=move&lang=en"), Some(Link::Lang(true, Some(l))) if matches!(*l, Link::Scene(..))));
        assert!(matches!(parse("lang=ru"), Some(Link::Lang(false, None))));
        assert!(matches!(parse("demo=nope"), Some(Link::Bad(_))));
        // встроенное задание и вариант
        let k = crate::tasks::TASKS.iter().position(|t| t.id == "cone-section").unwrap();
        assert!(matches!(parse("#task=cone-section&v=17"), Some(Link::Task(i, 17)) if i == k));
        assert!(matches!(parse("task=cone-section"), Some(Link::Task(i, 0)) if i == k));
        assert!(matches!(parse("task=nope"), Some(Link::Bad(e)) if e.contains("nope")));
        assert!(matches!(parse("task=cone-section&v=x"), Some(Link::Bad(_))));
        // короткая запись для ИИ-агентов
        assert!(
            matches!(parse("#draw=A(1,2,3);B(40,5,9);AB=seg(A,B)~Отрезок&play"), Some(Link::Scene(s, true, _)) if s.objects.len() == 3)
        );
        assert!(matches!(parse("draw=A(1,2,3);d=seg(A,Z)"), Some(Link::Bad(e)) if e.contains("«Z»")));
        assert!(parse("").is_none() && parse("#top").is_none());
        let json = serde_json::to_string(&Scene::demo()).unwrap();
        let enc: String =
            json.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        match parse(&format!("#scene={enc}")) {
            Some(Link::Scene(s, false, _)) => assert_eq!(serde_json::to_string(&*s).unwrap(), json),
            _ => panic!("scene"),
        }
        assert_eq!(pct_decode("%D0%BF%D1%80%20x%"), "пр x%");
        // минимальная сцена, написанная вручную: без next_id, цветов и видимости
        let min = r#"{"objects":[{"id":0,"name":"A","def":{"Point":{"p":{"x":10,"y":20,"z":30}}}},
            {"id":1,"name":"B","def":{"Point":{"p":{"x":60,"y":5,"z":0}}}},
            {"id":2,"name":"AB","def":{"Segment":{"a":0,"b":1}}}]}"#;
        match parse(&format!("scene={min}")) {
            Some(Link::Scene(s, _, _)) => {
                assert_eq!(s.next_id, 3);
                assert!(s.objects.iter().all(|o| o.visible));
                assert!(matches!(s.evaluate().get(&2), Some(Geo::Segment(..))));
            }
            _ => panic!("минимальная сцена"),
        }
        for e in crate::homework::EXAMPLES.iter() {
            assert!(matches!(parse(&format!("example={}", e.id)), Some(Link::Scene(..))));
        }
    }

    #[test]
    fn comments_to_steps() {
        let mut s = (crate::homework::EXAMPLES[0].build)();
        assert_eq!(add_comment(&mut s, "0", "Почему MN — горизонталь?", "Аня", false).unwrap(), "условие");
        let second = s.get(s.steps()[1]).unwrap().name.clone();
        assert!(add_comment(&mut s, "2", "проверьте координаты", "", true).unwrap().contains(&second));
        add_comment(&mut s, "β", "β ⊥ π₁", "Claude", true).unwrap();
        assert!(add_comment(&mut s, "999", "x", "", true).is_err());
        assert!(add_comment(&mut s, "нет такого", "x", "", true).is_err());
        assert!(add_comment(&mut s, "1", "  ", "", true).is_err());
        let j = comments_json(&s);
        let a = j.as_array().unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(a[0]["step"], 0);
        assert_eq!(a[1]["step"], 2);
        assert_eq!(a[2]["object"], "β");
        assert!(a[2]["ai"].as_bool().unwrap());
        // комментарии сохраняются в файле сцены
        let back: Scene = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(comments_json(&back), j);
        assert_eq!(crate::scene::iso_from_unix(1_796_910_600), "2026-12-10T13:50:00Z");
    }

    /// Примеры сцен в llms.txt и SKILL.md должны открываться без ошибок.
    #[test]
    fn doc_samples_load() {
        let docs = [include_str!("../../llms.txt"), include_str!("../../skills/project-draft/SKILL.md")];
        let mut n = 0;
        for d in docs {
            for block in d.split("```json").skip(1) {
                let json = block.split("```").next().unwrap_or("");
                if !json.contains("\"objects\"") || json.contains('…') {
                    continue;
                }
                let s = Scene::from_json(json).unwrap_or_else(|e| panic!("{e}: {json}"));
                let g = s.evaluate();
                for o in &s.objects {
                    assert!(!matches!(g.get(&o.id), Some(Geo::Invalid(_)) | None), "{}", o.name);
                }
                n += 1;
            }
        }
        assert_eq!(n, 2);
    }
}
