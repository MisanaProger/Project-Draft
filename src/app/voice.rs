//! Озвучивание пояснений пошагового просмотра русским голосом — синтезом речи
//! браузера (Web Speech API, `speechSynthesis`): без ключей и сервера.
//! В настольной версии озвучки нет.

// В настольной версии разбор текста нужен только тестам.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

/// Название латинской буквы, как её читают в геометрии.
fn latin(c: char) -> Option<&'static str> {
    Some(match c.to_ascii_uppercase() {
        'A' => "а",
        'B' => "бэ",
        'C' => "цэ",
        'D' => "дэ",
        'E' => "е",
        'F' => "эф",
        'G' => "гэ",
        'H' => "аш",
        'I' => "и",
        'J' => "йот",
        'K' => "ка",
        'L' => "эль",
        'M' => "эм",
        'N' => "эн",
        'O' => "о",
        'P' => "пэ",
        'Q' => "ку",
        'R' => "эр",
        'S' => "эс",
        'T' => "тэ",
        'U' => "у",
        'V' => "вэ",
        'W' => "дубль-вэ",
        'X' => "икс",
        'Y' => "игрек",
        'Z' => "зэт",
        _ => return None,
    })
}

/// Греческая буква или математический знак — словами.
fn symbol(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => "альфа",
        'β' => "бета",
        'γ' | 'Γ' => "гамма",
        'δ' => "дельта",
        'Δ' => "треугольник",
        'ε' => "эпсилон",
        'θ' | 'Θ' => "тэта",
        'λ' | 'Λ' => "лямбда",
        'μ' => "мю",
        'π' => "пи",
        'ρ' => "ро",
        'σ' | 'Σ' => "сигма",
        'τ' => "тау",
        'φ' | 'Φ' => "фи",
        'ψ' | 'Ψ' => "пси",
        'ω' | 'Ω' => "омега",
        '∩' => "пересечение",
        '∪' => "объединение",
        '⊥' => "перпендикулярно",
        '∥' => "параллельно",
        '≡' => "совпадает с",
        '∈' => "принадлежит",
        '∉' => "не принадлежит",
        '⊂' => "лежит в",
        '∠' => "угол",
        '≈' => "примерно",
        '≠' => "не равно",
        '=' => "равно",
        '≤' => "меньше или равно",
        '≥' => "больше или равно",
        '<' => "меньше",
        '>' => "больше",
        '+' => "плюс",
        '−' => "минус",
        '±' => "плюс-минус",
        '·' | '*' | '∙' => "умножить на",
        '/' | '÷' | '∶' => "делить на",
        '√' => "корень из",
        '∛' => "кубический корень из",
        'Ø' | 'ø' | '⌀' => "диаметр",
        '□' => "квадрат",
        '∅' => "пустое множество",
        '∞' => "бесконечность",
        '^' => "в степени",
        '%' => "процентов",
        '→' => "в",
        '×' => "на",
        _ => return None,
    })
}

/// Функции и слова формул (латиницей) — по-русски.
fn function(w: &str) -> Option<&'static str> {
    Some(match w.to_lowercase().as_str() {
        "sin" => "синус",
        "cos" => "косинус",
        "tg" | "tan" => "тангенс",
        "ctg" | "cot" | "cotg" => "котангенс",
        "sec" => "секанс",
        "cosec" | "csc" => "косеканс",
        "arcsin" | "asin" => "арксинус",
        "arccos" | "acos" => "арккосинус",
        "arctg" | "arctan" | "atan" | "atan2" => "арктангенс",
        "arcctg" | "acot" => "арккотангенс",
        "sh" | "sinh" => "гиперболический синус",
        "ch" | "cosh" => "гиперболический косинус",
        "th" | "tanh" => "гиперболический тангенс",
        "sqrt" => "корень из",
        "cbrt" => "кубический корень из",
        "ln" => "натуральный логарифм",
        "lg" => "десятичный логарифм",
        "log" => "логарифм",
        "exp" => "экспонента",
        "abs" => "модуль",
        "max" => "максимум",
        "min" => "минимум",
        "pi" => "пи",
        "const" => "константа",
        _ => return None,
    })
}

/// Русская буква-индекс (Xк, Dц) — названием.
fn cyr_letter(c: char) -> Option<&'static str> {
    Some(match c.to_lowercase().next()? {
        'а' => "а",
        'б' => "бэ",
        'в' => "вэ",
        'г' => "гэ",
        'д' => "дэ",
        'е' => "е",
        'ж' => "жэ",
        'з' => "зэ",
        'и' => "и",
        'к' => "ка",
        'л' => "эль",
        'м' => "эм",
        'н' => "эн",
        'о' => "о",
        'п' => "пэ",
        'р' => "эр",
        'с' => "эс",
        'т' => "тэ",
        'у' => "у",
        'ф' => "эф",
        'х' => "ха",
        'ц' => "цэ",
        'ч' => "чэ",
        'ш' => "ша",
        'я' => "я",
        _ => return None,
    })
}

/// Цифра нижнего/верхнего индекса → обычная.
fn index_digit(c: char) -> Option<char> {
    let sub = "₀₁₂₃₄₅₆₇₈₉";
    sub.chars().position(|x| x == c).map(|i| (b'0' + i as u8) as char)
}

/// Цифра верхнего индекса (степень) → обычная.
fn power_digit(c: char) -> Option<char> {
    let sup = "⁰¹²³⁴⁵⁶⁷⁸⁹";
    sup.chars().position(|x| x == c).map(|i| (b'0' + i as u8) as char)
}

/// Форма слова после числа: 1 градус, 2 градуса, 5 градусов (`forms` — для 1, 2, 5);
/// дробное число — «градуса».
fn plural<'a>(num: &str, forms: [&'a str; 3]) -> &'a str {
    if num.contains([',', '.']) {
        return forms[1];
    }
    let n: u64 = num.parse().unwrap_or(5);
    match (n % 10, n % 100) {
        (1, r) if r != 11 => forms[0],
        (2..=4, r) if !(12..=14).contains(&r) => forms[1],
        _ => forms[2],
    }
}

/// Последнее число в уже собранном тексте (для «30 градусов»).
fn last_number(out: &str) -> Option<String> {
    let t = out.trim_end();
    let tail: String = t.chars().rev().take_while(|c| c.is_ascii_digit() || *c == ',').collect::<Vec<_>>().into_iter().rev().collect();
    let tail = tail.trim_start_matches(',').to_string();
    (!tail.is_empty() && tail.chars().next().is_some_and(|c| c.is_ascii_digit())).then_some(tail)
}

/// Сокращения — полностью (до разбора по знакам).
const ABBR: [(&str, &str); 12] = [
    ("и т. д.", "и так далее"),
    ("и т.д.", "и так далее"),
    ("т. к.", "так как"),
    ("т.к.", "так как"),
    ("т. е.", "то есть"),
    ("т.е.", "то есть"),
    ("т. ч.", "том числе"),
    ("см. ", "смотри "),
    ("рис. ", "рисунок "),
    ("НВ", "натуральная величина"),
    ("ГОСТ", "гост"),
    ("ЛНН", "линия наибольшего наклона"),
];

/// Текст пояснения → текст для синтеза речи: обозначения, формулы и знаки словами
/// («A′B′ ⊥ h′» → «а штрих бэ штрих перпендикулярно аш штрих», «sin 30°» → «синус 30 градусов»,
/// «Ø60» → «диаметр 60»).
pub fn speech_text(s: &str) -> String {
    let mut src = s.to_string();
    for (a, b) in ABBR {
        src = src.replace(a, b);
    }
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let word = |out: &mut String, w: &str| {
        if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(w);
        out.push(' ');
    };
    let is_cyr = |c: char| c.is_alphabetic() && !c.is_ascii() && ('\u{0400}'..='\u{04FF}').contains(&c);
    // скобки: отдельно стоящая «(пояснение)» — пауза, у формулы «sin(t)» — нет
    let mut parens: Vec<bool> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let prev = if i > 0 { chars[i - 1] } else { ' ' };
        let next = chars.get(i + 1).copied().unwrap_or(' ');
        // нумерация «1) …» — «Первое, …»
        if c.is_ascii_digit() && next == ')' && (i == 0 || prev.is_whitespace()) {
            let n = c.to_digit(10).unwrap_or(0) as usize;
            let ord = ["", "Первое", "Второе", "Третье", "Четвёртое", "Пятое", "Шестое", "Седьмое", "Восьмое", "Девятое"];
            if (1..ord.len()).contains(&n) && chars.get(i + 2).is_none_or(|c| c.is_whitespace()) {
                word(&mut out, ord[n]);
                out.push_str(", ");
                i += 2;
                continue;
            }
        }
        // единицы после числа: 80 мм, 5 см
        if is_cyr(c) && !is_cyr(prev) {
            let start = i;
            let mut j = i;
            while j < chars.len() && is_cyr(chars[j]) {
                j += 1;
            }
            let w: String = chars[start..j].iter().collect();
            let unit = match w.as_str() {
                "мм" => Some(["миллиметр", "миллиметра", "миллиметров"]),
                "см" => Some(["сантиметр", "сантиметра", "сантиметров"]),
                _ => None,
            };
            if let (Some(forms), Some(n)) = (unit, last_number(&out)) {
                word(&mut out, plural(&n, forms));
                i = j;
                continue;
            }
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            let after = chars.get(i).copied().unwrap_or(' ');
            if let Some(f) = function(&w) {
                // sin, cos, tg, sqrt… (не часть слова и не имя с индексом)
                word(&mut out, f);
            } else if w == "R" && after.is_ascii_digit() {
                // R10 — радиус (ГОСТ 2.307)
                word(&mut out, "радиус");
            } else if w.len() <= 3 || (w.len() <= 6 && w.chars().all(|c| c.is_ascii_uppercase())) {
                // обозначения: A, MN, ABC, SABC — по буквам
                for l in w.chars() {
                    word(&mut out, latin(l).unwrap_or(""));
                }
                // русская буква-индекс: Xк, Dц
                if is_cyr(after) && !chars.get(i + 1).copied().is_some_and(is_cyr) {
                    word(&mut out, cyr_letter(after).unwrap_or(""));
                    i += 1;
                }
            } else {
                word(&mut out, &w);
            }
            continue;
        }
        match c {
            // штрих после числа — минуты угла (30°15′)
            '′' | '\'' if prev.is_ascii_digit() => {
                let n = last_number(&out).unwrap_or_default();
                word(&mut out, plural(&n, ["минута", "минуты", "минут"]));
            }
            '′' | '\'' => word(&mut out, "штрих"),
            '″' => word(&mut out, "два штриха"),
            '‴' => word(&mut out, "три штриха"),
            '°' => {
                let n = last_number(&out).unwrap_or_default();
                word(&mut out, plural(&n, ["градус", "градуса", "градусов"]));
            }
            'ᴵ' | 'ⱽ' | 'ᵛ' => {
                // Aᴵⱽ, Aᵛ — проекции на π₄, π₅
                let start = i;
                while i < chars.len() && matches!(chars[i], 'ᴵ' | 'ⱽ' | 'ᵛ') {
                    i += 1;
                }
                let w: String = chars[start..i].iter().collect();
                word(&mut out, if w == "ᴵⱽ" { "четыре" } else { "пять" });
                continue;
            }
            // дробная точка — запятая (0.5 → 0,5)
            // кроме номера стандарта: ГОСТ 2.307 — «гост 2 307»
            '.' if prev.is_ascii_digit() && next.is_ascii_digit() => {
                let t = out.trim_end().trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
                out.push(if t.ends_with("гост") { ' ' } else { ',' });
            }
            // дефис: в слове (фронтально-проецирующая) — как есть; перед числом или
            // между обозначениями — минус; отдельно стоящий — пауза
            '-' if prev.is_alphabetic() && next.is_alphabetic() && !prev.is_ascii() => out.push('-'),
            '-' if next.is_ascii_digit() || next.is_ascii_alphabetic() || next == '(' => word(&mut out, "минус"),
            '-' => out.push_str(", "),
            _ => {
                if let Some(d) = index_digit(c) {
                    // индекс — отдельным числом: π₁₂ → «пи 1 2»
                    word(&mut out, &d.to_string());
                } else if let Some(d) = power_digit(c) {
                    word(
                        &mut out,
                        match d {
                            '2' => "в квадрате",
                            '3' => "в кубе",
                            _ => "в степени",
                        },
                    );
                    if !matches!(d, '2' | '3') {
                        word(&mut out, &d.to_string());
                    }
                } else if let Some(w) = symbol(c) {
                    word(&mut out, w);
                } else if c == '—' || c == '–' || c == ';' {
                    out.push_str(", ");
                } else if c == '(' {
                    let pause = prev.is_whitespace() || i == 0;
                    parens.push(pause);
                    out.push_str(if pause { ", " } else { " " });
                } else if c == ')' {
                    out.push_str(if parens.pop().unwrap_or(false) { ", " } else { " " });
                } else if let Some(w) = sub_letter(c) {
                    word(&mut out, w);
                } else if matches!(c, '[' | ']' | '{' | '}' | '«' | '»' | '"' | '|') {
                    out.push(' ');
                } else if matches!(c as u32, 0x2190..=0x21FF | 0x25A0..=0x25FF | 0x2600..=0x27BF | 0x1F000..=0x1FFFF) {
                    // стрелки, значки ◀ ▶ ✉ — не читать
                    out.push(' ');
                } else {
                    out.push(c);
                }
            }
        }
        i += 1;
    }
    let mut t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for (a, b) in [(" ,", ","), (" .", "."), (" :", ":"), (",,", ","), (",.", "."), (",:", ":"), (", ,", ",")] {
        while t.contains(a) {
            t = t.replace(a, b);
        }
    }
    t.trim_start_matches([',', ' ']).trim_end_matches([',', ' ']).to_string()
}

/// Буква нижнего индекса (Oₖ, xₙ).
fn sub_letter(c: char) -> Option<&'static str> {
    Some(match c {
        'ₖ' => "ка",
        'ₙ' => "эн",
        'ₘ' => "эм",
        'ᵢ' => "и",
        'ⱼ' => "йот",
        'ₓ' => "икс",
        'ₒ' => "о",
        'ₐ' => "а",
        'ₜ' => "тэ",
        'ₚ' => "пэ",
        'ₛ' => "эс",
        'ₗ' => "эль",
        'ₕ' => "аш",
        _ => return None,
    })
}

/// Нейросетевые голоса Piper (работают в браузере, web/piper.js): id, название.
/// Каждый скачивается один раз (≈ 63 МБ) и хранится в кэше браузера.
pub const PIPER_VOICES: [(&str, &str); 4] = [
    ("ru_RU-irina-medium", "Ирина (женский)"),
    ("ru_RU-denis-medium", "Денис (мужской)"),
    ("ru_RU-dmitri-medium", "Дмитрий (мужской)"),
    ("ru_RU-ruslan-medium", "Руслан (мужской)"),
];

/// Префикс имени голоса в настройках для нейросетевых голосов: `piper:ru_RU-irina-medium`.
pub const PIPER: &str = "piper:";

/// Состояние нейросетевого голоса.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PiperStatus {
    /// "off", "loading", "ready", "error".
    pub state: String,
    pub voice: String,
    /// Доля загрузки модели, 0…1.
    pub progress: f32,
    pub message: String,
}

/// Выбранный голос (имя голоса браузера, `piper:…` — нейросетевой, пусто — лучший
/// русский браузера) и скорость речи (1 — обычная). Нейросетевой голос начинает
/// загружаться сразу (из кэша — быстро).
pub fn set_prefs(voice: &str, rate: f32) {
    #[cfg(target_arch = "wasm32")]
    {
        web::PREFS.with(|p| {
            let mut p = p.borrow_mut();
            if p.0 != voice || p.1 != rate {
                *p = (voice.to_string(), rate);
            }
        });
        if let Some(id) = voice.strip_prefix(PIPER)
            && let Some(st) = piper_status()
            && st.voice != id
        {
            web::piper_call("load", &[id.into()]);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (voice, rate);
}

/// Состояние нейросетевого голоса (`None` — нет web/piper.js).
pub fn piper_status() -> Option<PiperStatus> {
    #[cfg(target_arch = "wasm32")]
    return web::piper_status();
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// Загрузить нейросетевой голос заново (после ошибки).
pub fn piper_reload(id: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        web::piper_call("stop", &[]);
        web::piper_force_load(id);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = id;
}

/// Русские голоса браузера: сначала лучшие («естественные»).
pub fn voices() -> Vec<String> {
    #[cfg(target_arch = "wasm32")]
    return web::voices();
    #[cfg(not(target_arch = "wasm32"))]
    Vec::new()
}

/// Нейросетевой голос выбран и готов.
#[cfg(target_arch = "wasm32")]
fn piper_ready() -> bool {
    let chosen = web::PREFS.with(|p| p.borrow().0.strip_prefix(PIPER).map(str::to_string));
    chosen.is_some_and(|id| piper_status().is_some_and(|s| s.state == "ready" && s.voice == id))
}

/// Произнести текст по-русски (прерывает предыдущий). Нейросетевым голосом, если он
/// выбран и загружен, иначе — голосом браузера.
pub fn speak(text: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        web::stop();
        web::piper_call("stop", &[]);
        let t = speech_text(text);
        if piper_ready() {
            let rate = web::PREFS.with(|p| p.borrow().1);
            web::piper_call("speak", &[t.as_str().into(), (rate as f64).into()]);
        } else {
            web::speak(&t);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = text;
}

/// Заранее синтезировать текст (следующий шаг) нейросетевым голосом.
pub fn prefetch(text: &str) {
    #[cfg(target_arch = "wasm32")]
    if piper_ready() && !text.trim().is_empty() {
        let rate = web::PREFS.with(|p| p.borrow().1);
        web::piper_call("prefetch", &[speech_text(text).as_str().into(), (rate as f64).into()]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = text;
}

/// Замолчать.
pub fn stop() {
    #[cfg(target_arch = "wasm32")]
    {
        web::stop();
        web::piper_call("stop", &[]);
    }
}

/// Идёт ли (или ждёт) речь.
pub fn busy() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::busy() || web::piper_call("busy", &[]).and_then(|v| v.as_bool()).unwrap_or(false);
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Есть ли синтез речи в этом браузере.
pub fn available() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::synth().is_some() || piper_status().is_some();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use wasm_bindgen::{JsCast, prelude::Closure};
    use web_sys::{SpeechSynthesis, SpeechSynthesisUtterance};

    thread_local! {
        /// Номер текущей озвучки (у прерванной — старый: её событие `end` не в счёт).
        static GEN: Cell<u32> = const { Cell::new(0) };
        /// Идёт озвучка с этим номером; крайний срок (мс) на случай, если браузер
        /// не пришлёт `end`.
        static ACTIVE: Cell<Option<(u32, f64)>> = const { Cell::new(None) };
        /// Голос (имя, пусто — автоматически) и скорость.
        pub static PREFS: RefCell<(String, f32)> = const { RefCell::new((String::new(), 1.0)) };
    }

    /// Оценка голоса: «естественные» нейросетевые лучше.
    fn score(name: &str) -> i32 {
        if name.contains("Natural") || name.contains("Online") || name.contains("Neural") {
            3
        } else if name.contains("Google") {
            2
        } else if name.contains("Milena") || name.contains("Yuri") || name.contains("Katya") {
            1
        } else {
            0
        }
    }

    fn ru_voices(s: &SpeechSynthesis) -> Vec<web_sys::SpeechSynthesisVoice> {
        let mut v: Vec<web_sys::SpeechSynthesisVoice> = s
            .get_voices()
            .iter()
            .filter_map(|v| v.dyn_into::<web_sys::SpeechSynthesisVoice>().ok())
            .filter(|v| v.lang().to_lowercase().starts_with("ru"))
            .collect();
        v.sort_by_key(|v| -score(&v.name()));
        v
    }

    pub fn voices() -> Vec<String> {
        synth().map(|s| ru_voices(&s).iter().map(|v| v.name()).collect()).unwrap_or_default()
    }

    fn piper() -> Option<wasm_bindgen::JsValue> {
        let w = web_sys::window()?;
        js_sys::Reflect::get(&w, &"pdPiper".into()).ok().filter(|v| v.is_object())
    }

    /// Вызвать `window.pdPiper[name](args…)`.
    pub fn piper_call(name: &str, args: &[wasm_bindgen::JsValue]) -> Option<wasm_bindgen::JsValue> {
        let p = piper()?;
        let f: js_sys::Function = js_sys::Reflect::get(&p, &name.into()).ok()?.dyn_into().ok()?;
        f.apply(&p, &args.iter().cloned().collect::<js_sys::Array>()).ok()
    }

    pub fn piper_force_load(id: &str) {
        piper_call("load", &[id.into(), true.into()]);
    }

    pub fn piper_status() -> Option<super::PiperStatus> {
        let v = piper_call("status", &[])?;
        let get = |k: &str| js_sys::Reflect::get(&v, &k.into()).ok();
        Some(super::PiperStatus {
            state: get("state").and_then(|x| x.as_string()).unwrap_or_default(),
            voice: get("voice").and_then(|x| x.as_string()).unwrap_or_default(),
            progress: get("progress").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
            message: get("message").and_then(|x| x.as_string()).unwrap_or_default(),
        })
    }

    pub fn synth() -> Option<SpeechSynthesis> {
        web_sys::window()?.speech_synthesis().ok()
    }

    /// Голос: выбранный пользователем, иначе лучший русский.
    fn russian(s: &SpeechSynthesis) -> Option<web_sys::SpeechSynthesisVoice> {
        let want = PREFS.with(|p| p.borrow().0.clone());
        let list = ru_voices(s);
        list.iter().find(|v| !want.is_empty() && v.name() == want).cloned().or_else(|| list.into_iter().next())
    }

    /// Части текста по предложениям, не длиннее ~200 знаков: Chrome обрывает
    /// одну длинную фразу примерно через 15 с.
    fn chunks(text: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut cur = String::new();
        for w in text.split_inclusive(['.', '!', '?', ';', ',']) {
            if !cur.is_empty() && cur.chars().count() + w.chars().count() > 200 {
                out.push(std::mem::take(&mut cur));
            }
            cur.push_str(w);
        }
        if !cur.trim().is_empty() {
            out.push(cur);
        }
        out
    }

    pub fn speak(text: &str) {
        let Some(s) = synth() else { return };
        let g = GEN.with(|c| {
            c.set(c.get().wrapping_add(1));
            c.get()
        });
        ACTIVE.with(|a| a.set(None));
        s.cancel();
        let parts = chunks(text);
        if parts.is_empty() {
            return;
        }
        let voice = russian(&s);
        // крайний срок: ~120 мс на знак + 5 с запаса (обычно речь ~70 мс на знак)
        let deadline = js_sys::Date::now() + text.chars().count() as f64 * 120.0 + 5000.0;
        ACTIVE.with(|a| a.set(Some((g, deadline))));
        let n = parts.len();
        for (i, part) in parts.into_iter().enumerate() {
            let Ok(u) = SpeechSynthesisUtterance::new_with_text(&part) else { continue };
            u.set_lang("ru-RU");
            u.set_rate(PREFS.with(|p| p.borrow().1).clamp(0.5, 2.0));
            if let Some(v) = &voice {
                u.set_voice(Some(v));
            }
            if i + 1 == n {
                // конец последней части — озвучка закончена (если это ещё она)
                let done = Closure::<dyn Fn()>::new(move || {
                    ACTIVE.with(|a| {
                        if a.get().is_some_and(|(k, _)| k == g) {
                            a.set(None);
                        }
                    });
                })
                .into_js_value();
                u.set_onend(Some(done.unchecked_ref()));
                u.set_onerror(Some(done.unchecked_ref()));
            }
            s.speak(&u);
        }
    }

    pub fn stop() {
        GEN.with(|c| c.set(c.get().wrapping_add(1)));
        ACTIVE.with(|a| a.set(None));
        if let Some(s) = synth() {
            s.cancel();
        }
    }

    /// Озвучка ещё идёт: не пришло `end` последней части и не вышел срок
    /// (после срока — пока браузер говорит, но не дольше 30 с).
    pub fn busy() -> bool {
        let now = js_sys::Date::now();
        ACTIVE.with(|a| match a.get() {
            Some((_, d)) if now < d || (now < d + 30_000.0 && synth().is_some_and(|s| s.speaking() || s.pending())) => true,
            Some(_) => {
                a.set(None);
                false
            }
            None => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::speech_text;

    /// Все пояснения встроенных примеров: напечатать (cargo test voice -- --nocapture).
    #[test]
    fn examples_print() {
        for e in crate::homework::EXAMPLES.iter() {
            let s = (e.build)();
            println!("== {}\n{}", e.id, speech_text(&s.about));
            for o in &s.objects {
                if !o.note.is_empty() {
                    println!("{} | {}", o.note, speech_text(&o.note));
                }
            }
        }
    }

    #[test]
    fn readable() {
        assert_eq!(speech_text("H = MN ∩ β"), "аш равно эм эн пересечение бета");
        assert_eq!(speech_text("A′B′ ⊥ h′ на π₁"), "а штрих бэ штрих перпендикулярно аш штрих на пи 1");
        assert_eq!(speech_text("Точка K — вход"), "Точка ка, вход");
        assert_eq!(speech_text("Aᴵⱽ на π₄"), "а четыре на пи 4");
        assert_eq!(speech_text("Натуральная величина ΔABC"), "Натуральная величина треугольник а бэ цэ");
        assert_eq!(speech_text("угол 30°"), "угол 30 градусов");
        assert_eq!(speech_text("A — (95; 10; 15)"), "а, 95, 10, 15");
        assert_eq!(speech_text("BH = AH/√3 (половина стороны). Далее"), "бэ аш равно а аш делить на корень из 3, половина стороны. Далее");
        assert_eq!(speech_text("надпись «Плоскость α» к K′"), "надпись Плоскость альфа к ка штрих");
        // диаметр, радиус, функции, степени, корни
        assert_eq!(speech_text("Цилиндр Ø60, сфера ⌀160, R10"), "Цилиндр диаметр 60, сфера диаметр 160, радиус 10");
        assert_eq!(speech_text("h = l·sin 30°"), "аш равно эль умножить на синус 30 градусов");
        assert_eq!(speech_text("tg α = 0.5"), "тангенс альфа равно 0,5");
        assert_eq!(speech_text("x(t) = 40·cos(t), arctg(2)"), "икс тэ равно 40 умножить на косинус тэ, арктангенс 2");
        assert_eq!(speech_text("BH = AH/√3"), "бэ аш равно а аш делить на корень из 3");
        assert_eq!(speech_text("S = a² + b³"), "эс равно а в квадрате плюс бэ в кубе");
        assert_eq!(speech_text("угол 1°, 2°, 22,5°, 11°"), "угол 1 градус, 2 градуса, 22,5 градуса, 11 градусов");
        assert_eq!(speech_text("45°30′"), "45 градусов 30 минут");
        assert_eq!(speech_text("Dк = 140, Xц = -40"), "дэ ка равно 140, икс цэ равно минус 40");
        assert_eq!(
            speech_text("Пирамида SABC, AD = 80 мм, 1 мм, 22 мм"),
            "Пирамида эс а бэ цэ, а дэ равно 80 миллиметров, 1 миллиметр, 22 миллиметра"
        );
        assert_eq!(speech_text("1) π₄ ⊥ π₁. 2) Центр Oₖ (на оси) ◀ ▶"), "Первое, пи 4 перпендикулярно пи 1. Второе, Центр о ка, на оси");
        assert_eq!(speech_text("по ГОСТ 2.307, шаг 2.5"), "по гост 2 307, шаг 2,5");
        assert_eq!(speech_text("фронтально-проецирующая, т. к. НВ"), "фронтально-проецирующая, так как натуральная величина");
    }
}
