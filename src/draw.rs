//! Короткая запись сцены для ссылок `#draw=…` — чтобы ИИ-агент (или человек) мог
//! написать построение прямо в адресе страницы, без JSON и URL-кодирования.
//!
//! ```text
//! #draw=A(95,10,15);B(55,60,65);C(15,15,25);α=plane(A,B,C);D(90,55,55);E(25,15,10);
//!       d=seg(D,E);K=PointLP(d,α)~Точка_пересечения_прямой_с_плоскостью~red;
//!       note(K,Точка_встречи);about=Найти_точку_пересечения_d_с_α
//! ```
//!
//! - Операторы разделяются `;` (или переводом строки).
//! - `A(x,y,z)` — точка по координатам (то же `A=(x,y,z)`, `A=Point(x,y,z)`).
//! - `имя=Def(аргументы)` — объект: `Def` — имя определения из формата сцены JSON
//!   (`PointLP`, `SurfInter`…) или короткий синоним (`seg`, `line`, `plane`…).
//!   Аргументы — по порядку полей определения или по имени `поле:значение`;
//!   значения: имя объекта выше по списку, число, список `[A,B,C]`, `H`/`V`/`W`,
//!   `X`/`Y`/`Z`, `true`/`false`, формула (для `CurveEq`).
//! - Добавки после `)` через `~`: текст — пояснение к шагу (`_` — пробел),
//!   `hide` — скрыть, `2d` — только на эпюре, цвет — `red`, `blue`… или `d63c32`.
//! - `note(объект, текст[, dx, dy])` — выноска (сноска) по ГОСТ 2.316 к проекции
//!   объекта на π₁; `объект/V` — на π₂, `объект/W` — на π₃; `dx, dy` — где надпись
//!   относительно объекта (мм эпюра, y вниз). `note([u,v], текст)` — надпись без выноски.
//! - `about=текст` — условие задачи (показывается в начале пошагового просмотра).
//! - Запись можно разбить на строки (оператор в строке); строки `// …` — комментарии.

use crate::scene::{EpPt, Id, Scene};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Тип поля определения: как превращать текст аргумента в значение JSON.
#[derive(Clone, Copy, PartialEq)]
enum T {
    /// Ссылка на объект (по имени).
    Id,
    /// Ссылка или `null`.
    OptId,
    /// Список ссылок `[A,B,C]`.
    Ids,
    Num,
    Int,
    Bool,
    /// Строка как есть (формула).
    Str,
    /// Текст: `_` — пробел.
    Text,
    /// Плоскость проекций `H`/`V`/`W`.
    Proj,
    Axis,
    /// Вид проецирующей плоскости.
    PKind,
    /// Вид линии плоскости.
    LKind,
    /// Плоскость для вращения: `H`/`V`/`W` или имя доп. плоскости.
    Rot,
    /// Пара чисел `[a,b]`.
    Pair,
    /// Способ посредников.
    Method,
    /// Точка эпюра: проекция объекта (`A`, `A/V`) или место `[u,v]`.
    Ep,
    /// Значение JSON как есть.
    Raw,
}

/// Поле: имя, тип, значение по умолчанию (JSON; `None` — обязательно, `""` — не писать).
type Field = (&'static str, T, Option<&'static str>);

/// Определение: имя в JSON, синонимы, поля по порядку.
type DefSpec = (&'static str, &'static [&'static str], &'static [Field]);

use T::*;

const DEFS: &[DefSpec] = &[
    ("PointLL", &["meet2", "пересечение"], &[("a", Id, None), ("b", Id, None)]),
    ("PointLP", &["meet"], &[("line", Id, None), ("plane", Id, None)]),
    ("Segment", &["seg", "отрезок"], &[("a", Id, None), ("b", Id, None)]),
    ("Line", &["line", "прямая"], &[("a", Id, None), ("b", Id, None)]),
    ("LinePP", &[], &[("a", Id, None), ("b", Id, None)]),
    ("Plane3P", &["plane", "плоскость", "tri"], &[("a", Id, None), ("b", Id, None), ("c", Id, None)]),
    ("PlanePL", &[], &[("p", Id, None), ("line", Id, None)]),
    ("PlaneLL", &[], &[("a", Id, None), ("b", Id, None)]),
    ("PlaneLevel", &["level"], &[("axis", Axis, None), ("value", Num, None)]),
    ("PlaneProj", &[], &[("kind", PKind, None), ("line", Id, None)]),
    ("PlanePerp", &[], &[("p", Id, None), ("line", Id, None)]),
    ("PlanePar", &[], &[("p", Id, None), ("plane", Id, None)]),
    ("PlaneTraces", &["traces"], &[("x", Num, None), ("ah", Num, None), ("af", Num, None)]),
    ("PlaneTangent", &["tangent"], &[("surf", Id, None), ("p", Id, None)]),
    ("PointFoot", &["foot"], &[("p", Id, None), ("to", Id, None)]),
    ("LinePerp", &["perp"], &[("p", Id, None), ("to", Id, None)]),
    ("LinePar", &["par"], &[("p", Id, None), ("line", Id, None)]),
    ("PlaneLine", &[], &[("plane", Id, None), ("p", Id, None), ("kind", LKind, None)]),
    ("LineNormal", &["normal"], &[("surf", Id, None), ("p", Id, None)]),
    ("Circle", &["circle"], &[("c", Id, None), ("axis", Axis, Some("\"Z\"")), ("r", Num, None)]),
    ("Circle3P", &[], &[("a", Id, None), ("b", Id, None), ("c", Id, None)]),
    ("CircleCPP", &[], &[("c", Id, None), ("a", Id, None), ("b", Id, None)]),
    ("Arc3P", &["arc"], &[("a", Id, None), ("b", Id, None), ("c", Id, None)]),
    ("ArcC", &[], &[("c", Id, None), ("a", Id, None), ("b", Id, None), ("big", Bool, Some("false"))]),
    ("Spline", &["spline", "curve"], &[("pts", Ids, None), ("closed", Bool, Some("false"))]),
    ("Bezier", &["bezier"], &[("pts", Ids, None)]),
    (
        "CurveEq",
        &[],
        &[("x", Str, None), ("y", Str, None), ("z", Str, None), ("t0", Num, None), ("t1", Num, None), ("origin", OptId, Some("null"))],
    ),
    ("SurfCyl", &["cyl", "cylinder"], &[("dir", Id, None), ("genr", Id, None), ("bound", OptId, Some("null"))]),
    ("SurfCone", &["cone"], &[("dir", Id, None), ("apex", Id, None)]),
    ("SurfRuled", &[], &[("a", Id, None), ("b", Id, None)]),
    ("SurfRev", &["rev"], &[("axis", Id, None), ("genr", Id, None)]),
    ("Sphere", &["sphere", "сфера"], &[("c", Id, None), ("r", Num, None)]),
    ("SphereCP", &[], &[("c", Id, None), ("p", Id, None)]),
    ("Ellipsoid", &[], &[("c", Id, None), ("rx", Num, None), ("ry", Num, None), ("rz", Num, None)]),
    ("SurfLoft", &["loft"], &[("sects", Ids, None)]),
    ("SurfSweep", &["sweep"], &[("sect", Id, None), ("guides", Ids, None)]),
    ("Torus", &["torus"], &[("c", Id, None), ("axis", Axis, Some("\"Z\"")), ("big", Num, None), ("small", Num, None)]),
    (
        "AuxProj",
        &["aux"],
        &[
            ("base", Proj, None),
            ("parent", OptId, Some("null")),
            ("p", Pair, None),
            ("q", Pair, None),
            ("side", Num, Some("1")),
            ("align", Raw, Some("null")),
        ],
    ),
    ("PointRot", &["rot"], &[("p", Id, None), ("c", Id, None), ("plane", Rot, None), ("angle", Num, None)]),
    (
        "PointMove",
        &["move"],
        &[("p", Id, None), ("c", Id, None), ("plane", Rot, None), ("angle", Num, Some("0")), ("shift", Pair, Some("[0,0]"))],
    ),
    (
        "PointAlign",
        &["align"],
        &[
            ("p", Id, None),
            ("plane", Id, None),
            ("onto", Proj, None),
            ("level", OptId, Some("null")),
            ("flip", Bool, Some("false")),
            ("frac", Num, Some("1")),
            ("back", Bool, Some("false")),
        ],
    ),
    ("TrueLen", &["truelen", "нв"], &[("seg", Id, None), ("field", Rot, Some("{\"Main\":\"H\"}")), ("flip", Bool, Some("false"))]),
    ("EpLine", &[], &[("a", Ep, None), ("b", Ep, None), ("dashed", Bool, Some("false")), ("ext", Bool, Some("false"))]),
    ("Dim", &["dim", "размер"], &[("a", Ep, None), ("b", Ep, None), ("off", Num, Some("10")), ("text", Text, Some("\"\""))]),
    ("SectionTrue", &[], &[("sect", Id, None), ("onto", Proj, None), ("flip", Bool, Some("false"))]),
    ("SurfSection", &["section", "сечение"], &[("surf", Id, None), ("plane", Id, None)]),
    (
        "SurfInter",
        &["inter"],
        &[("a", Id, None), ("b", Id, None), ("method", Method, Some("")), ("meds", Int, Some("")), ("step", Int, Some(""))],
    ),
    ("PointLS", &[], &[("line", Id, None), ("surf", Id, None), ("index", Int, Some("0"))]),
    ("PointSurf", &[], &[("surf", Id, None), ("proj", Proj, None), ("uv", Pair, None), ("back", Bool, Some("false"))]),
    ("Pyramid", &["pyramid", "пирамида"], &[("base", Ids, None), ("apex", Id, None)]),
    ("Prism", &["prism", "призма"], &[("base", Ids, None), ("top", Id, None)]),
    ("Unfold", &["unfold"], &[("solid", Id, None), ("at", Pair, None)]),
];

/// Синонимы выноски (сноски).
const NOTE: [&str; 5] = ["note", "сноска", "выноска", "callout", "Note"];

/// Разделить по `sep` на верхнем уровне (вне скобок).
fn split_top(s: &str, seps: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth <= 0 && seps.contains(&ch) {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out
}

/// Операторы записи: разделители — `;` и перевод строки вне скобок. В тексте пояснения
/// (после `~`) `;` — разделитель, только если за ним начинается новый оператор
/// (`имя=…`, `имя(…)`): «~Отрезок AH; длину находим отдельно» — один оператор.
fn split_statements(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_text = false;
    // начинается ли с позиции i новый оператор: имя, затем `=` или `(`
    let starts_statement = |i: usize| {
        let mut j = i;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        let k0 = j;
        while j < chars.len() && !matches!(chars[j], '=' | '(' | ')' | ';' | ',' | '~' | ' ' | '\n') {
            j += 1;
        }
        j > k0 && j < chars.len() && matches!(chars[j], '=' | '(')
    };
    for (i, &ch) in chars.iter().enumerate() {
        match ch {
            '(' | '[' | '{' if !in_text => depth += 1,
            ')' | ']' | '}' if !in_text => depth -= 1,
            '~' if depth <= 0 => in_text = true,
            // условие задачи — тоже текст
            '=' if depth <= 0 && matches!(cur.trim(), "about" | "условие") => in_text = true,
            _ => {}
        }
        let sep = depth <= 0 && (ch == '\n' || (ch == ';' && (!in_text || starts_statement(i + 1))));
        if sep {
            out.push(std::mem::take(&mut cur));
            in_text = false;
            depth = 0;
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out
}

/// Индекс закрывающей скобки для открывающей в позиции `open`.
fn closing(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, ch) in s[open..].char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Текст из ссылки: `_` и `+` — пробелы.
fn text(s: &str) -> String {
    s.replace(['_', '+'], " ").trim().to_string()
}

fn num(s: &str) -> Result<f64, String> {
    s.trim().replace('−', "-").parse::<f64>().map_err(|_| format!("«{s}» — не число"))
}

fn list(s: &str) -> Option<Vec<String>> {
    let s = s.trim();
    let inner = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')).or_else(|| s.strip_prefix('(').and_then(|r| r.strip_suffix(')')))?;
    Some(split_top(inner, &[',']).into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
}

fn color(s: &str) -> Option<[u8; 3]> {
    let named = match s.to_lowercase().as_str() {
        "red" | "красный" => [214, 60, 50],
        "blue" | "синий" => [38, 139, 210],
        "green" | "зелёный" | "зеленый" => [60, 150, 60],
        "orange" | "оранжевый" => [230, 130, 20],
        "purple" | "violet" | "фиолетовый" => [130, 80, 190],
        "magenta" | "pink" => [200, 60, 150],
        "cyan" | "teal" => [20, 150, 160],
        "brown" | "коричневый" => [140, 90, 50],
        "black" | "чёрный" | "черный" => [30, 30, 30],
        "gray" | "grey" | "серый" => [120, 120, 120],
        h if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) => {
            let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
            [v(0), v(2), v(4)]
        }
        _ => return None,
    };
    Some(named)
}

struct Builder {
    objects: Vec<Value>,
    names: HashMap<String, Id>,
    about: String,
    /// Надписи, место которых считается от объекта: id надписи → смещение.
    place: Vec<(Id, (f64, f64))>,
}

impl Builder {
    fn id(&self, name: &str) -> Result<Id, String> {
        let n = name.trim();
        self.names.get(n).copied().ok_or_else(|| format!("нет объекта «{n}» (объявите его раньше)"))
    }

    fn proj(s: &str) -> Result<&'static str, String> {
        Ok(match s.trim().to_lowercase().as_str() {
            "h" | "π1" | "π₁" | "1" | "p1" => "H",
            "v" | "π2" | "π₂" | "2" | "p2" => "V",
            "w" | "π3" | "π₃" | "3" | "p3" => "W",
            _ => return Err(format!("«{s}» — не плоскость проекций (H, V, W)")),
        })
    }

    /// Точка эпюра: `[u,v]`, `A` (π₁), `A/V`, `A'`, `A''`.
    fn ep(&self, s: &str) -> Result<Value, String> {
        let s = s.trim();
        if let Some(v) = list(s) {
            if v.len() != 2 {
                return Err(format!("«{s}»: нужно [u,v]"));
            }
            return Ok(json!({"Fixed": [num(&v[0])?, num(&v[1])?]}));
        }
        let (name, pr) = if let Some((n, p)) = s.rsplit_once('/') {
            (n, Self::proj(p)?)
        } else if let Some(n) = s.strip_suffix("'''").or_else(|| s.strip_suffix('‴')) {
            (n, "W")
        } else if let Some(n) = s.strip_suffix("''").or_else(|| s.strip_suffix('″')) {
            (n, "V")
        } else if let Some(n) = s.strip_suffix('\'').or_else(|| s.strip_suffix('′')) {
            (n, "H")
        } else {
            (s, "H")
        };
        Ok(json!({"On": [self.id(name)?, {"Main": pr}]}))
    }

    fn value(&self, t: T, s: &str) -> Result<Value, String> {
        let s = s.trim();
        if t != Str && t != Text && s.starts_with('{') {
            return serde_json::from_str(s).map_err(|e| format!("«{s}»: {e}"));
        }
        Ok(match t {
            Id => json!(self.id(s)?),
            OptId => match s {
                "" | "null" | "-" | "none" => Value::Null,
                _ => json!(self.id(s)?),
            },
            Ids => {
                let v = list(s).ok_or_else(|| format!("«{s}»: нужен список [A,B,C]"))?;
                Value::Array(v.iter().map(|n| self.id(n).map(|i| json!(i))).collect::<Result<_, _>>()?)
            }
            Num => json!(num(s)?),
            Int => json!(num(s)?.round().max(0.0) as u64),
            Bool => json!(matches!(s.to_lowercase().as_str(), "true" | "1" | "yes" | "да" | "big" | "closed" | "flip")),
            Str => json!(s),
            Text => json!(text(s)),
            Proj => json!(Self::proj(s)?),
            Axis => json!(match s.to_lowercase().as_str() {
                "x" => "X",
                "y" => "Y",
                "z" => "Z",
                _ => return Err(format!("«{s}» — не ось (X, Y, Z)")),
            }),
            PKind => json!(match s.to_lowercase().as_str() {
                "horizontal" | "h" | "1" => "Horizontal",
                "frontal" | "v" | "f" | "2" => "Frontal",
                "profile" | "w" | "p" | "3" => "Profile",
                _ => return Err(format!("«{s}» — не вид проецирующей плоскости (Horizontal, Frontal, Profile)")),
            }),
            LKind => json!(match s.to_lowercase().as_str() {
                "h" => "H",
                "f" => "F",
                "p" => "P",
                "slopeh" | "slope" => "SlopeH",
                "slopev" => "SlopeV",
                _ => return Err(format!("«{s}» — не вид линии плоскости (H, F, P, SlopeH, SlopeV)")),
            }),
            Rot => match Self::proj(s) {
                Ok(p) => json!({"Main": p}),
                Err(_) => json!({"Aux": self.id(s)?}),
            },
            Pair => {
                let v = list(s).ok_or_else(|| format!("«{s}»: нужно [a,b]"))?;
                if v.len() != 2 {
                    return Err(format!("«{s}»: нужно [a,b]"));
                }
                json!([num(&v[0])?, num(&v[1])?])
            }
            Method => {
                let l = s.to_lowercase();
                match l.as_str() {
                    "none" => json!("None"),
                    "auto" => json!("Auto"),
                    "spheres" => json!("Spheres"),
                    "eccentric" => json!("Eccentric"),
                    "projecting" => json!("Projecting"),
                    "pencil" => json!("Pencil"),
                    "edges" => json!("Edges"),
                    _ => match l.strip_prefix("planes").map(|a| a.trim_matches(|c: char| !c.is_alphanumeric())) {
                        Some("x") => json!({"Planes": "X"}),
                        Some("y") => json!({"Planes": "Y"}),
                        Some("z" | "") => json!({"Planes": "Z"}),
                        _ => return Err(format!("«{s}» — не способ (Auto, PlanesZ, Spheres, Eccentric, Projecting, Pencil, Edges)")),
                    },
                }
            }
            Ep => self.ep(s)?,
            Raw => serde_json::from_str(s).map_err(|e| format!("«{s}»: {e}"))?,
        })
    }

    fn push(&mut self, name: String, def: Value, mods: &[String]) -> Id {
        let id = self.objects.len() as Id;
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        o.insert("name".into(), json!(name));
        o.insert("def".into(), def);
        for m in mods {
            let ml = m.trim().to_lowercase();
            match ml.as_str() {
                "" => {}
                "hide" | "hidden" | "скрыть" => {
                    o.insert("visible".into(), json!(false));
                }
                "2d" | "hide3d" | "only2d" => {
                    o.insert("hide3d".into(), json!(true));
                }
                _ => match color(&ml) {
                    Some(c) => {
                        o.insert("color".into(), json!(c));
                    }
                    None => {
                        o.insert("note".into(), json!(text(m)));
                    }
                },
            }
        }
        self.objects.push(Value::Object(o));
        if !name.is_empty() {
            self.names.insert(name, id);
        }
        id
    }

    fn statement(&mut self, st: &str) -> Result<(), String> {
        let st = st.trim();
        if st.is_empty() {
            return Ok(());
        }
        // добавки после последней закрывающей скобки: `~текст~red~hide`
        let (core, mods) = match st.find('~') {
            Some(i) if st[..i].contains('(') || st[..i].contains('=') => (st[..i].trim(), split_top(&st[i + 1..], &['~'])),
            _ => (st, Vec::new()),
        };
        // `about=текст` — условие задачи
        if let Some(t) = core.strip_prefix("about=").or_else(|| core.strip_prefix("условие=")) {
            self.about = text(t);
            return Ok(());
        }
        // имя=…
        let (name, rhs) = match core.split_once('=') {
            Some((n, r)) if !n.contains('(') => (n.trim().to_string(), r.trim()),
            _ => (String::new(), core),
        };
        let Some(open) = rhs.find('(') else {
            return Err("нет скобок: ожидается A(x,y,z) или имя=Def(…)".into());
        };
        let close = closing(rhs, open).ok_or("не закрыта скобка")?;
        let head = rhs[..open].trim();
        let args: Vec<String> = split_top(&rhs[open + 1..close], &[',']).into_iter().map(|a| a.trim().to_string()).collect();
        let args: Vec<String> = if args.len() == 1 && args[0].is_empty() { Vec::new() } else { args };
        // точка: A(x,y,z), A=(x,y,z), A=Point(x,y,z)
        let point_head = head.is_empty() || head.eq_ignore_ascii_case("point") || head == "точка";
        if point_head || (name.is_empty() && args.len() == 3 && args.iter().all(|a| num(a).is_ok()) && !is_def(head)) {
            let name = if name.is_empty() { head.to_string() } else { name };
            if name.is_empty() || args.len() != 3 {
                return Err("точка: A(x,y,z)".into());
            }
            let p = json!({"Point": {"p": {"x": num(&args[0])?, "y": num(&args[1])?, "z": num(&args[2])?}}});
            self.push(name, p, &mods);
            return Ok(());
        }
        if NOTE.contains(&head) {
            return self.note(name, &args, &mods);
        }
        let spec = DEFS
            .iter()
            .find(|d| d.0.eq_ignore_ascii_case(head) || d.1.iter().any(|a| a.eq_ignore_ascii_case(head)))
            .ok_or_else(|| format!("неизвестное построение «{head}»"))?;
        let mut fields = Map::new();
        let mut pos = 0;
        for a in &args {
            // поле:значение (поле — из списка полей определения)
            if let Some((k, v)) = a.split_once(':')
                && let Some(f) = spec.2.iter().find(|f| f.0 == k.trim())
            {
                fields.insert(f.0.into(), self.value(f.1, v)?);
                continue;
            }
            let f = spec.2.get(pos).ok_or_else(|| format!("{}: лишний аргумент «{a}»", spec.0))?;
            fields.insert(f.0.into(), self.value(f.1, a)?);
            pos += 1;
        }
        for f in spec.2 {
            if fields.contains_key(f.0) {
                continue;
            }
            match f.2 {
                None => return Err(format!("{}: нет аргумента «{}»", spec.0, f.0)),
                Some("") => {}
                Some(d) => {
                    fields.insert(f.0.into(), serde_json::from_str(d).unwrap_or(Value::Null));
                }
            }
        }
        let name = if !name.is_empty() {
            name
        } else if matches!(spec.0, "Segment" | "Line") {
            // AB — по именам концов
            args.iter().take(2).map(|a| a.trim()).collect()
        } else {
            format!("{}{}", spec.1.first().unwrap_or(&spec.0), self.objects.len())
        };
        self.push(name, json!({ spec.0: fields }), &mods);
        Ok(())
    }

    /// `note(объект[/V], текст[, dx, dy])` или `note([u,v], текст)`.
    fn note(&mut self, name: String, args: &[String], mods: &[String]) -> Result<(), String> {
        let Some(target) = args.first().filter(|_| args.len() >= 2) else {
            return Err("сноска: note(объект, текст)".into());
        };
        // dx, dy — два последних аргумента, если это числа; запятые в тексте сохраняются
        let n = args.len();
        let (txt, off) = match (n >= 4).then(|| (num(&args[n - 2]), num(&args[n - 1]))) {
            Some((Ok(dx), Ok(dy))) => (args[1..n - 2].join(","), (dx, dy)),
            _ => (args[1..].join(","), (8.0, -10.0)),
        };
        let txt = &txt;
        let leader = self.ep(target)?;
        let name = if name.is_empty() { format!("сноска {}", self.place.len() + 1) } else { name };
        let def = if leader.get("Fixed").is_some() {
            json!({"Note": {"at": leader, "text": text(txt), "leader": null}})
        } else {
            json!({"Note": {"at": {"Fixed": [0.0, 0.0]}, "text": text(txt), "leader": leader}})
        };
        let id = self.push(name, def, mods);
        if leader.get("On").is_some() {
            self.place.push((id, off));
        }
        Ok(())
    }
}

fn is_def(head: &str) -> bool {
    NOTE.contains(&head) || DEFS.iter().any(|d| d.0.eq_ignore_ascii_case(head) || d.1.iter().any(|a| a.eq_ignore_ascii_case(head)))
}

/// Разобрать короткую запись (значение после `draw=`, возможно в URL-кодировке).
pub fn parse(src: &str) -> Result<Scene, String> {
    // закодированная целиком (encodeURIComponent) — раскодировать сразу,
    // иначе — по частям, чтобы %3B в тексте не стал разделителем
    let whole = ["%28", "%3B", "%3b", "%3D", "%3d"].iter().any(|p| src.contains(p));
    let src = if whole { crate::app::link_pct_decode(src) } else { src.to_string() };
    // строки-комментарии: `// …` (в многострочной записи)
    let src: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let mut b = Builder { objects: Vec::new(), names: HashMap::new(), about: String::new(), place: Vec::new() };
    for (k, st) in split_statements(&src).iter().enumerate() {
        let st = if whole { st.clone() } else { crate::app::link_pct_decode(st) };
        b.statement(&st).map_err(|e| format!("оператор {} «{}»: {e}", k + 1, st.trim()))?;
    }
    if b.objects.is_empty() {
        return Err("пустое построение".into());
    }
    let mut scene: Scene =
        serde_json::from_value(json!({"objects": b.objects, "about": b.about})).map_err(|e| format!("построение не прочитано: {e}"))?;
    scene.migrate_plane_names();
    // место надписей у выносок — рядом с объектом
    if !b.place.is_empty() {
        let g = scene.evaluate();
        for (id, (dx, dy)) in b.place {
            if let Some(o) = scene.get_mut(id)
                && let crate::scene::Def::Note { at, leader: Some(l), .. } = &mut o.def
                && let Some((u, v)) = l.resolve(&g)
            {
                *at = EpPt::Fixed([((u + dx) * 2.0).round() / 2.0, ((v + dy) * 2.0).round() / 2.0]);
            }
        }
    }
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Def, Geo};

    fn ok(src: &str) -> Scene {
        let s = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let g = s.evaluate();
        for o in &s.objects {
            assert!(!matches!(g.get(&o.id), Some(Geo::Invalid(_)) | None), "{}: {:?}", o.name, g.get(&o.id));
        }
        s
    }

    #[test]
    fn line_plane() {
        let s = ok("A(95,10,15);B(55,60,65);C(15,15,25);α=plane(A,B,C);D(90,55,55);E(25,15,10);\
             d=seg(D,E);K=PointLP(d,α)~Точка_K_=_d∩α~red;note(K,Точка_встречи);note(α/V,Плоскость_α,-20,-15);\
             about=Найти_точку_пересечения");
        assert_eq!(s.objects.len(), 10);
        assert_eq!(s.about, "Найти точку пересечения");
        let k = &s.objects[7];
        assert_eq!((k.name.as_str(), k.note.as_str(), k.color), ("K", "Точка K = d∩α", [214, 60, 50]));
        match &s.objects[8].def {
            Def::Note { at: EpPt::Fixed(w), text, leader: Some(EpPt::On(7, _)) } => {
                assert_eq!(text, "Точка встречи");
                assert!(w[0].abs() > 1.0);
            }
            d => panic!("{d:?}"),
        }
        // выноска к плоскости (центр треугольника на π₂)
        assert!(matches!(
            &s.objects[9].def,
            Def::Note { leader: Some(EpPt::On(3, crate::scene::RotPlane::Main(crate::geom::Proj::V))), .. }
        ));
    }

    #[test]
    fn encoded_and_variety() {
        // encodeURIComponent целиком
        let raw =
            "S(50,40,80);O(50,40,0);c=circle(O,Z,30);Φ=cone(c,S);A(10,10,10);B(90,70,60);l=line(A,B);M=PointLS(l,Φ);N=PointLS(l,Φ,1)~hide";
        let enc: String =
            raw.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
        let s = ok(&enc);
        assert_eq!(s.objects.len(), 9);
        assert!(!s.objects[8].visible);
        // ключевые аргументы, синонимы, списки
        let s = ok("A(0,0,0);B(60,0,0);C(30,50,0);S(30,20,70);Σ=pyramid([A,B,C],S);h=level(Z,30)~hide;\
                    s=section(Σ,h)~blue;AB=seg(A,B);T=TrueLen(seg:AB);dim(A,B,off:12);Γ=spline([A,S,B]);note(Γ,Кривая,_с_запятой)");
        assert!(matches!(&s.objects.last().unwrap().def, Def::Note { text, .. } if text == "Кривая, с запятой"));
        assert!(s.objects.iter().any(|o| o.name == "AB"));
    }

    #[test]
    fn semicolon_in_text() {
        let s = ok("about=Задача;_два_условия;A(1,2,3);B(9,8,7);AB=seg(A,B)~Отрезок_AB;_длину_находим_отдельно.~red;C(5,5,5)");
        assert_eq!(s.about, "Задача; два условия");
        assert_eq!(s.objects.len(), 4);
        assert_eq!(s.objects[2].note, "Отрезок AB; длину находим отдельно.");
        let s = ok("A(1,2,3)\nB(9,8,7)\nAB=seg(A,B)~Отрезок AB; длину находим отдельно; см. шаг 5\nnote(AB,НВ)");
        assert_eq!((s.objects.len(), s.objects[2].note.as_str()), (4, "Отрезок AB; длину находим отдельно; см. шаг 5"));
    }

    #[test]
    fn errors() {
        assert!(parse("A(1,2,3);d=seg(A,B)").unwrap_err().contains("«B»"));
        assert!(parse("A(1,2,3);x=nope(A)").unwrap_err().contains("nope"));
        assert!(parse("").is_err());
    }

    /// Ссылки `#draw=` в llms.txt, SKILL.md, index.html и README.md открываются без ошибок.
    #[test]
    fn doc_links() {
        let docs = [
            include_str!("../llms.txt"),
            include_str!("../skills/project-draft/SKILL.md"),
            include_str!("../index.html"),
            include_str!("../README.md"),
        ];
        let mut n = 0;
        for d in docs {
            for part in d.split("Project-Draft/#draw=").skip(1) {
                let link = part.split(|c: char| c.is_whitespace() || c == '<' || c == '`').next().unwrap_or("").replace("&amp;", "&");
                let link = link.strip_suffix("&play").unwrap_or(&link);
                let s = ok(link);
                assert!(s.objects.len() > 1 && !s.about.is_empty(), "{link}");
                n += 1;
            }
        }
        assert!(n >= 4, "{n}");
    }
}
