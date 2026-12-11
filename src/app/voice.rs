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
    use web_sys::{SpeechSynthesis, SpeechSynthesisUtterance};

    pub fn synth() -> Option<SpeechSynthesis> {
        web_sys::window()?.speech_synthesis().ok()
    }

    pub fn speak(text: &str) {
        let Some(s) = synth() else { return };
        s.cancel();
        if text.trim().is_empty() {
            return;
        }
        let Ok(u) = SpeechSynthesisUtterance::new_with_text(text) else { return };
        u.set_lang("ru-RU");
        u.set_rate(1.0);
        // русский голос: сначала «естественные» (Google, Microsoft … Online), затем любой ru
        let voices = s.get_voices();
        let mut best: Option<(i32, web_sys::SpeechSynthesisVoice)> = None;
        for v in voices.iter() {
            let Ok(v) = wasm_bindgen::JsCast::dyn_into::<web_sys::SpeechSynthesisVoice>(v) else { continue };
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
        if let Some((_, v)) = best {
            u.set_voice(Some(&v));
        }
        s.speak(&u);
    }

    pub fn stop() {
        if let Some(s) = synth() {
            s.cancel();
        }
    }

    pub fn busy() -> bool {
        synth().is_some_and(|s| s.speaking() || s.pending())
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
