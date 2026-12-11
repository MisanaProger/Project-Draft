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
    /// Ошибка разбора.
    Bad(String),
    /// Вид 3D (`axo=iso|dim|persp`) и, возможно, ещё ссылка.
    View(crate::view3d::Axo, Option<Box<Link>>),
    /// Язык интерфейса (`lang=en|ru`; `true` — английский) и, возможно, ещё ссылка.
    Lang(bool, Option<Box<Link>>),
    /// Загрузить решение по адресу (`#url=…`): сцена, запись `#draw`, задания.
    Url(String),
}

/// Распознать решение в произвольном тексте (из буфера обмена, файла, по адресу):
/// ссылка на Project Draft целиком, фрагмент (`draw=…`, `scene=…`, `example=…`), запись
/// построения (в одну строку или по оператору в строке), JSON сцены или заданий. Блок
/// кода из чата (```…```) распознаётся тоже.
pub fn detect(text: &str) -> Option<Link> {
    let mut t = text.trim();
    // блок кода из ответа нейросети: ```text … ```
    if let Some(start) = t.find("```") {
        let body = &t[start + 3..];
        let body = body.split_once('\n').map_or(body, |(lang, rest)| if lang.trim().contains(' ') { body } else { rest });
        t = body.split("```").next().unwrap_or(body).trim();
    }
    if t.is_empty() {
        return None;
    }
    // ссылка целиком: всё после первого #
    if (t.starts_with("http") || t.starts_with("www.") || t.contains("/#"))
        && let Some((_, frag)) = t.split_once('#')
    {
        return parse(frag.split_whitespace().next().unwrap_or(""));
    }
    let t = t.trim_start_matches('#');
    const KEYS: [&str; 7] = ["draw=", "d=", "scene=", "example=", "demo=", "tasks=", "url="];
    if KEYS.iter().any(|k| t.starts_with(k)) {
        return parse(t);
    }
    if t.starts_with('{') || t.starts_with('[') {
        let v: serde_json::Value = match serde_json::from_str(t) {
            Ok(v) => v,
            Err(e) => return Some(Link::Bad(format!("JSON не прочитан: {e}"))),
        };
        return Some(if v.get("objects").is_some() {
            match serde_json::from_value::<Scene>(v) {
                Ok(mut s) => {
                    s.migrate_plane_names();
                    Link::Scene(Box::new(s), false, "сцена".into())
                }
                Err(e) => Link::Bad(format!("сцена не прочитана: {e}")),
            }
        } else {
            Link::Tasks(t.to_string())
        });
    }
    // запись построения без «draw=»: A(1,2,3);B(…);AB=seg(A,B)…
    let (body, play) = match t.strip_suffix("&play") {
        Some(b) => (b, true),
        None => (t, false),
    };
    match crate::draw::parse(body) {
        Ok(s) => Some(Link::Scene(Box::new(s), play, "построение".into())),
        // похоже на запись (есть «имя(…)»), но с ошибкой — сказать, что не так
        Err(e) if body.contains('(') && body.contains(')') && !body.contains("objects") => Some(Link::Bad(e)),
        Err(_) => None,
    }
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
        "scene" => match serde_json::from_str::<Scene>(&pct_decode(val)) {
            Ok(mut s) => {
                s.migrate_plane_names();
                Link::Scene(Box::new(s), play, "сцена из ссылки".into())
            }
            Err(e) => Link::Bad(format!("сцена из ссылки не прочитана: {e}")),
        },
        "draw" | "d" => match crate::draw::parse(val) {
            Ok(s) => Link::Scene(Box::new(s), play, "построение из ссылки".into()),
            Err(e) => Link::Bad(format!("ссылка #draw: {e}")),
        },
        "tasks" => Link::Tasks(pct_decode(val)),
        "url" => {
            let u = pct_decode(val);
            if u.starts_with("https://") || u.starts_with("http://") {
                // добавка `&play` относится к ссылке Project Draft, не к адресу
                Link::Url(if play { format!("{u}&play") } else { u })
            } else {
                Link::Bad(format!("url: нужен адрес https://…, а не «{u}»"))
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
            Link::Bad(e) => self.form.message = Some((false, e)),
            Link::View(axo, rest) => {
                if let Some(l) = rest {
                    self.open_link(ctx, *l);
                }
                self.view3d.axo = axo;
            }
            Link::Url(u) => {
                let (url, play) = match u.strip_suffix("&play") {
                    Some(x) => (x.to_string(), true),
                    None => (u, false),
                };
                self.form.message = Some((true, format!("Загрузка решения: {url}…")));
                super::fetch_text(ctx, &url, if play { "url-play" } else { "url" });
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
        static REQUEST: RefCell<Vec<Req>> = const { RefCell::new(Vec::new()) };
        /// Время обновления, JSON сцены, JSON комментариев.
        static SCENE: RefCell<(f64, String, String)> = const { RefCell::new((-1.0, String::new(), String::new())) };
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
    pub fn publish_scene(ctx: &egui::Context, s: &Scene) {
        let now = ctx.input(|i| i.time);
        SCENE.with(|c| {
            let mut c = c.borrow_mut();
            if now - c.0 >= 0.5 || c.0 < 0.0 {
                *c = (now, serde_json::to_string(s).unwrap_or_default(), super::comments_json(s).to_string());
            } else {
                // пропущено — обновить в следующем кадре, иначе после затишья getScene()
                // вернёт старую сцену
                ctx.request_repaint_after(std::time::Duration::from_millis(600));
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

    /// Решение из чата: ссылка целиком, блок кода, многострочная запись, JSON.
    #[test]
    fn detect_solutions() {
        let scene = |l: Option<Link>| match l {
            Some(Link::Scene(s, play, _)) => (s.objects.len(), play),
            Some(Link::Bad(e)) => panic!("{e}"),
            _ => panic!("не сцена"),
        };
        // ссылка целиком
        assert_eq!(scene(detect("https://misanaproger.github.io/Project-Draft/#draw=A(1,2,3);B(9,8,7);AB=seg(A,B)&play")), (3, true));
        // ответ нейросети с текстом вокруг и многострочной записью с комментариями
        let answer = "Вот решение:\n\n```text\n// исходные точки\nA(95,10,15)\nB(55,60,65)\nC(15,15,25)\n\
                      α=plane(A,B,C)~Плоскость треугольника\n// искомая точка\nD(90,55,55);E(25,15,10)\nd=seg(D,E)\n\
                      K=meet(d,α)~K — точка пересечения d с α~red\nnote(K,Точка встречи)\n\
                      about=Найти точку пересечения прямой d с плоскостью α\n```\nСкопируйте и вставьте.";
        assert_eq!(scene(detect(answer)), (9, false));
        // фрагмент и запись без draw=
        assert_eq!(scene(detect("#draw=A(1,2,3);B(4,5,6)")), (2, false));
        assert_eq!(scene(detect("  A(1,2,3);B(4,5,6);l=line(A,B)  ")), (3, false));
        // JSON сцены и заданий
        let json = serde_json::to_string(&Scene::demo()).unwrap();
        assert_eq!(scene(detect(&format!("```json\n{json}\n```"))).0, Scene::demo().objects.len());
        assert!(matches!(detect(r#"{"title":"t","text":"x","scene":{"objects":[]},"given":[],"answers":[]}"#), Some(Link::Tasks(_))));
        // адрес для загрузки
        assert!(matches!(detect("url=https://raw.githubusercontent.com/u/r/main/s.txt"), Some(Link::Url(u)) if u.ends_with("s.txt")));
        assert!(
            matches!(parse("url=https%3A%2F%2Fexample.com%2Fa.json&play"), Some(Link::Url(u)) if u == "https://example.com/a.json&play")
        );
        assert!(matches!(parse("url=ftp://x"), Some(Link::Bad(_))));
        // ошибка в записи — с объяснением; посторонний текст — не решение
        assert!(matches!(detect("A(1,2,3);d=seg(A,B)"), Some(Link::Bad(e)) if e.contains("«B»")));
        assert!(detect("просто текст").is_none());
    }

    /// Блоки записи для вставки (```text без ссылки) в SKILL.md открываются без ошибок.
    #[test]
    fn doc_paste_blocks() {
        let doc = include_str!("../../skills/project-draft/SKILL.md");
        let mut n = 0;
        for block in doc.split("```text\n").skip(1) {
            let body = block.split("```").next().unwrap_or("");
            if body.trim_start().starts_with("http") {
                continue;
            }
            match detect(body) {
                Some(Link::Scene(s, ..)) => {
                    let g = s.evaluate();
                    assert!(s.objects.iter().all(|o| !matches!(g.get(&o.id), Some(Geo::Invalid(_)) | None)), "{body}");
                    assert!(!s.about.is_empty() && s.objects.iter().any(|o| o.note.contains(' ')));
                }
                _ => panic!("не открылось: {body}"),
            }
            n += 1;
        }
        assert!(n >= 1);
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
