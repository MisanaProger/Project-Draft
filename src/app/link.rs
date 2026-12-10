//! Управление приложением извне: адрес страницы и JavaScript-интерфейс.
//!
//! Фрагмент адреса (после `#`) открывает сцену:
//! - `#example=hw1` … `hw5` — учебный пример к задаче домашнего задания;
//! - `#demo=<имя>` — встроенный пример (`DEMOS`);
//! - `#scene=<JSON>` — сцена в формате файла `.json` (в URL-кодировке);
//! - `#tasks=<JSON>` — задания (открывается окно импорта заданий);
//! - добавка `&play` — открыть сцену в пошаговом просмотре.
//!
//! В браузере также доступен объект `window.projectDraft`:
//! `getScene()` → JSON текущей сцены, `setScene(json)`, `loadTasks(json)`,
//! `open(fragment)` — то же, что адрес `#…`, `help` — ссылка на описание.
//! Это интерфейс для ИИ-агентов и скриптов (см. llms.txt).
//! Настольная версия принимает фрагмент или путь к .json первым аргументом.

use super::*;

/// Встроенный пример: имя для `#demo=…` и построитель.
pub type Demo = (&'static str, fn() -> Scene);

/// Встроенные примеры по именам для `#demo=…`.
pub const DEMOS: [Demo; 10] = [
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
];

/// Что открыть по ссылке.
pub enum Link {
    /// Сцена, открыть ли пошаговый просмотр, что открыто (для сообщения).
    Scene(Box<Scene>, bool, String),
    /// Текст заданий для окна импорта.
    Tasks(String),
    /// Ошибка разбора.
    Bad(String),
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

/// Разобрать фрагмент адреса (без `#`).
pub fn parse(fragment: &str) -> Option<Link> {
    let f = fragment.trim_start_matches('#').trim();
    if f.is_empty() {
        return None;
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
        "scene" => match serde_json::from_str::<Scene>(&pct_decode(val)) {
            Ok(mut s) => {
                s.migrate_plane_names();
                Link::Scene(Box::new(s), play, "сцена из ссылки".into())
            }
            Err(e) => Link::Bad(format!("сцена из ссылки не прочитана: {e}")),
        },
        "tasks" => Link::Tasks(pct_decode(val)),
        _ => return None,
    })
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
            Link::Bad(e) => self.form.message = Some((false, e)),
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
            if let Some(f) = web::take_request()
                && let Some(link) = parse(&f)
            {
                self.open_link(ctx, link);
            }
            web::publish_scene(ctx, &self.scene);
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
        static REQUEST: RefCell<Option<String>> = const { RefCell::new(None) };
        static SCENE: RefCell<(f64, String)> = const { RefCell::new((-1.0, String::new())) };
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

    pub fn take_request() -> Option<String> {
        REQUEST.with(|r| r.borrow_mut().take())
    }

    /// Обновлять JSON сцены для `getScene()` не чаще двух раз в секунду.
    pub fn publish_scene(ctx: &egui::Context, s: &Scene) {
        let now = ctx.input(|i| i.time);
        SCENE.with(|c| {
            let mut c = c.borrow_mut();
            if now - c.0 >= 0.5 || c.0 < 0.0 {
                *c = (now, serde_json::to_string(s).unwrap_or_default());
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
                REQUEST.with(|r| *r.borrow_mut() = Some(f));
                // getScene() сразу после setScene() должен вернуть новую сцену
                SCENE.with(|c| c.borrow_mut().0 = -1.0);
                ctx.request_repaint();
            })
            .into_js_value()
        };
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
        assert!(matches!(parse("demo=nope"), Some(Link::Bad(_))));
        assert!(parse("").is_none() && parse("#top").is_none());
        let json = serde_json::to_string(&Scene::demo()).unwrap();
        let enc: String = json
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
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
                let mut s: Scene = serde_json::from_str(json).unwrap_or_else(|e| panic!("{e}: {json}"));
                s.migrate_plane_names();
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
