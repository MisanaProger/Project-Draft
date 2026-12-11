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
        '∠' => "угол",
        '≈' => "примерно",
        '≠' => "не равно",
        '=' => "равно",
        '→' => "в",
        '°' => "градусов",
        '×' => "на",
        _ => return None,
    })
}

/// Цифра нижнего/верхнего индекса → обычная.
fn index_digit(c: char) -> Option<char> {
    let sub = "₀₁₂₃₄₅₆₇₈₉";
    let sup = "⁰¹²³⁴⁵⁶⁷⁸⁹";
    sub.chars().position(|x| x == c).or_else(|| sup.chars().position(|x| x == c)).map(|i| (b'0' + i as u8) as char)
}

/// Текст пояснения → текст для синтеза речи: обозначения словами
/// («A′B′ ⊥ h′» → «а штрих бэ штрих перпендикулярно аш штрих»).
pub fn speech_text(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let word = |out: &mut String, w: &str| {
        if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(w);
        out.push(' ');
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            // латинское слово: обозначения (до 3 букв: A, MN, ABC) — по буквам
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            if w.len() <= 3 {
                for l in w.chars() {
                    word(&mut out, latin(l).unwrap_or(""));
                }
            } else {
                word(&mut out, &w);
            }
            continue;
        }
        match c {
            '′' | '\'' => word(&mut out, "штрих"),
            '″' => word(&mut out, "два штриха"),
            '‴' => word(&mut out, "три штриха"),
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
            _ => {
                if let Some(d) = index_digit(c) {
                    // индекс — отдельным числом: π₁₂ → «пи один два»
                    word(&mut out, &d.to_string());
                } else if let Some(w) = symbol(c) {
                    word(&mut out, w);
                } else if c == '—' || c == '–' || c == ';' {
                    out.push_str(", ");
                } else if matches!(c, '(' | ')' | '[' | ']' | '«' | '»' | '"') {
                    out.push(' ');
                } else {
                    out.push(c);
                }
            }
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",").replace(" .", ".")
}

/// Произнести текст по-русски (прерывает предыдущий).
pub fn speak(text: &str) {
    #[cfg(target_arch = "wasm32")]
    web::speak(&speech_text(text));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = text;
}

/// Замолчать.
pub fn stop() {
    #[cfg(target_arch = "wasm32")]
    web::stop();
}

/// Идёт ли (или ждёт) речь.
pub fn busy() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::busy();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Есть ли синтез речи в этом браузере.
pub fn available() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::synth().is_some();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::Cell;
    use wasm_bindgen::{JsCast, prelude::Closure};
    use web_sys::{SpeechSynthesis, SpeechSynthesisUtterance};

    thread_local! {
        /// Номер текущей озвучки (у прерванной — старый: её событие `end` не в счёт).
        static GEN: Cell<u32> = const { Cell::new(0) };
        /// Идёт озвучка с этим номером; крайний срок (мс) на случай, если браузер
        /// не пришлёт `end`.
        static ACTIVE: Cell<Option<(u32, f64)>> = const { Cell::new(None) };
    }

    pub fn synth() -> Option<SpeechSynthesis> {
        web_sys::window()?.speech_synthesis().ok()
    }

    /// Русский голос: сначала «естественные» (Microsoft … Online/Natural), Google, затем любой ru.
    fn russian(s: &SpeechSynthesis) -> Option<web_sys::SpeechSynthesisVoice> {
        let mut best: Option<(i32, web_sys::SpeechSynthesisVoice)> = None;
        for v in s.get_voices().iter() {
            let Ok(v) = v.dyn_into::<web_sys::SpeechSynthesisVoice>() else { continue };
            if !v.lang().to_lowercase().starts_with("ru") {
                continue;
            }
            let name = v.name();
            let score = if name.contains("Natural") || name.contains("Online") {
                3
            } else if name.contains("Google") {
                2
            } else if name.contains("Milena") || name.contains("Yuri") {
                1
            } else {
                0
            };
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, v));
            }
        }
        best.map(|b| b.1)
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
            u.set_rate(1.0);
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

    #[test]
    fn readable() {
        assert_eq!(speech_text("H = MN ∩ β"), "аш равно эм эн пересечение бета");
        assert_eq!(speech_text("A′B′ ⊥ h′ на π₁"), "а штрих бэ штрих перпендикулярно аш штрих на пи 1");
        assert_eq!(speech_text("Точка K — вход"), "Точка ка, вход");
        assert_eq!(speech_text("Aᴵⱽ на π₄"), "а четыре на пи 4");
        assert_eq!(speech_text("Натуральная величина ΔABC"), "Натуральная величина треугольник а бэ цэ");
        assert_eq!(speech_text("угол 30°"), "угол 30 градусов");
        assert_eq!(speech_text("A — (95; 10; 15)"), "а, 95, 10, 15");
        assert_eq!(speech_text("надпись «Плоскость α» к K′"), "надпись Плоскость альфа к ка штрих");
    }
}
