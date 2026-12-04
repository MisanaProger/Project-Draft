//! Разбор и вычисление формул параметрических кривых: x(t), y(t), z(t).
//!
//! Поддерживается: числа (`2`, `0.5`, `1e-3`), параметр `t`, константы `pi` (`π`) и `e`,
//! операции `+ - * / ^` (также `**`), скобки, неявное умножение (`2t`, `3sin(t)`, `2pi t`),
//! функции `sin cos tan asin acos atan sinh cosh tanh sqrt abs exp ln log log10 floor ceil
//! round sign` и функции двух аргументов `atan2 pow min max`.

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    T,
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Fun(Fun, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fun {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Sqrt,
    Abs,
    Exp,
    Ln,
    Log10,
    Floor,
    Ceil,
    Round,
    Sign,
    Atan2,
    Pow,
    Min,
    Max,
}

impl Fun {
    fn by_name(n: &str) -> Option<(Fun, usize)> {
        use Fun::*;
        Some(match n {
            "sin" => (Sin, 1),
            "cos" => (Cos, 1),
            "tan" | "tg" => (Tan, 1),
            "asin" | "arcsin" => (Asin, 1),
            "acos" | "arccos" => (Acos, 1),
            "atan" | "arctan" | "arctg" => (Atan, 1),
            "sinh" | "sh" => (Sinh, 1),
            "cosh" | "ch" => (Cosh, 1),
            "tanh" | "th" => (Tanh, 1),
            "sqrt" => (Sqrt, 1),
            "abs" => (Abs, 1),
            "exp" => (Exp, 1),
            "ln" | "log" => (Ln, 1),
            "log10" | "lg" => (Log10, 1),
            "floor" => (Floor, 1),
            "ceil" => (Ceil, 1),
            "round" => (Round, 1),
            "sign" | "sgn" => (Sign, 1),
            "atan2" => (Atan2, 2),
            "pow" => (Pow, 2),
            "min" => (Min, 2),
            "max" => (Max, 2),
            _ => return None,
        })
    }
}

impl Expr {
    /// Зависит ли формула от параметра t.
    pub fn uses_t(&self) -> bool {
        match self {
            Expr::Num(_) => false,
            Expr::T => true,
            Expr::Neg(a) => a.uses_t(),
            Expr::Bin(_, a, b) => a.uses_t() || b.uses_t(),
            Expr::Fun(_, args) => args.iter().any(Expr::uses_t),
        }
    }

    pub fn eval(&self, t: f64) -> f64 {
        match self {
            Expr::Num(v) => *v,
            Expr::T => t,
            Expr::Neg(a) => -a.eval(t),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(t), b.eval(t));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
            Expr::Fun(f, args) => {
                let a = args[0].eval(t);
                let b = || args[1].eval(t);
                match f {
                    Fun::Sin => a.sin(),
                    Fun::Cos => a.cos(),
                    Fun::Tan => a.tan(),
                    Fun::Asin => a.asin(),
                    Fun::Acos => a.acos(),
                    Fun::Atan => a.atan(),
                    Fun::Sinh => a.sinh(),
                    Fun::Cosh => a.cosh(),
                    Fun::Tanh => a.tanh(),
                    Fun::Sqrt => a.sqrt(),
                    Fun::Abs => a.abs(),
                    Fun::Exp => a.exp(),
                    Fun::Ln => a.ln(),
                    Fun::Log10 => a.log10(),
                    Fun::Floor => a.floor(),
                    Fun::Ceil => a.ceil(),
                    Fun::Round => a.round(),
                    Fun::Sign => {
                        if a == 0.0 {
                            0.0
                        } else {
                            a.signum()
                        }
                    }
                    Fun::Atan2 => a.atan2(b()),
                    Fun::Pow => a.powf(b()),
                    Fun::Min => a.min(b()),
                    Fun::Max => a.max(b()),
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Id(String),
    Op(char),
    LP,
    RP,
    Comma,
}

fn lex(s: &str) -> Result<Vec<(Tok, usize)>, String> {
    let ch: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < ch.len() {
        let c = ch[i];
        let start = i;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && ch.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            while i < ch.len() && (ch[i].is_ascii_digit() || ch[i] == '.') {
                i += 1;
            }
            // показатель степени: 1e-3, 2E5
            if i < ch.len()
                && (ch[i] == 'e' || ch[i] == 'E')
                && let Some(k) = ch.get(i + 1)
                && (k.is_ascii_digit() || ((*k == '-' || *k == '+') && ch.get(i + 2).is_some_and(|d| d.is_ascii_digit())))
            {
                i += 2;
                while i < ch.len() && ch[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let txt: String = ch[start..i].iter().collect();
            let v = txt.parse::<f64>().map_err(|_| format!("неверное число «{txt}»"))?;
            out.push((Tok::Num(v), start));
            continue;
        }
        if c == 'π' {
            out.push((Tok::Id("pi".into()), start));
            i += 1;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            while i < ch.len() && (ch[i].is_alphanumeric() || ch[i] == '_') {
                i += 1;
            }
            out.push((Tok::Id(ch[start..i].iter().collect::<String>().to_lowercase()), start));
            continue;
        }
        let t = match c {
            '+' | '-' | '/' | '^' => Tok::Op(c),
            '−' => Tok::Op('-'),
            '·' | '×' => Tok::Op('*'),
            '*' if ch.get(i + 1) == Some(&'*') => {
                i += 1;
                Tok::Op('^')
            }
            '*' => Tok::Op('*'),
            '(' | '[' => Tok::LP,
            ')' | ']' => Tok::RP,
            ',' | ';' => Tok::Comma,
            _ => return Err(format!("непонятный символ «{c}» (позиция {})", start + 1)),
        };
        out.push((t, start));
        i += 1;
    }
    Ok(out)
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }
    fn pos(&self) -> usize {
        self.toks.get(self.i).map(|t| t.1 + 1).unwrap_or(0)
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let mut a = self.term()?;
        while let Some(Tok::Op(op @ ('+' | '-'))) = self.peek().cloned() {
            self.i += 1;
            let b = self.term()?;
            a = Expr::Bin(op, Box::new(a), Box::new(b));
        }
        Ok(a)
    }
    fn term(&mut self) -> Result<Expr, String> {
        let mut a = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op(op @ ('*' | '/'))) => {
                    let op = *op;
                    self.i += 1;
                    let b = self.unary()?;
                    a = Expr::Bin(op, Box::new(a), Box::new(b));
                }
                // неявное умножение: 2t, 3sin(t), (t+1)(t-1)
                Some(Tok::Num(_) | Tok::Id(_) | Tok::LP) => {
                    let b = self.power()?;
                    a = Expr::Bin('*', Box::new(a), Box::new(b));
                }
                _ => return Ok(a),
            }
        }
    }
    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.i += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Tok::Op('+')) => {
                self.i += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }
    fn power(&mut self) -> Result<Expr, String> {
        let a = self.atom()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.i += 1;
            let b = self.unary()?; // правоассоциативно: 2^3^2 = 2^9, t^-1
            return Ok(Expr::Bin('^', Box::new(a), Box::new(b)));
        }
        Ok(a)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let pos = self.pos();
        let Some((tok, _)) = self.toks.get(self.i).cloned() else {
            return Err("формула оборвалась".into());
        };
        self.i += 1;
        match tok {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::LP => {
                let e = self.expr()?;
                if self.peek() != Some(&Tok::RP) {
                    return Err(format!("не хватает «)» (позиция {})", self.pos().max(pos)));
                }
                self.i += 1;
                Ok(e)
            }
            Tok::Id(n) => match n.as_str() {
                "t" => Ok(Expr::T),
                "pi" => Ok(Expr::Num(std::f64::consts::PI)),
                "e" => Ok(Expr::Num(std::f64::consts::E)),
                _ => {
                    let Some((f, arity)) = Fun::by_name(&n) else {
                        return Err(format!("неизвестное имя «{n}» (позиция {pos}); переменная — t"));
                    };
                    if self.peek() != Some(&Tok::LP) {
                        return Err(format!("после «{n}» нужны скобки: {n}(…)"));
                    }
                    self.i += 1;
                    let mut args = vec![self.expr()?];
                    while self.peek() == Some(&Tok::Comma) {
                        self.i += 1;
                        args.push(self.expr()?);
                    }
                    if self.peek() != Some(&Tok::RP) {
                        return Err(format!("не хватает «)» после аргументов {n}"));
                    }
                    self.i += 1;
                    if args.len() != arity {
                        return Err(format!("{n}: нужно аргументов — {arity}, указано {}", args.len()));
                    }
                    Ok(Expr::Fun(f, args))
                }
            },
            Tok::Op(c) => Err(format!("лишний знак «{c}» (позиция {pos})")),
            Tok::RP => Err(format!("лишняя «)» (позиция {pos})")),
            Tok::Comma => Err(format!("запятая вне функции (позиция {pos}); дробная часть — через точку")),
        }
    }
}

/// Разобрать формулу от параметра `t`.
pub fn parse(s: &str) -> Result<Expr, String> {
    let toks = lex(s)?;
    if toks.is_empty() {
        return Err("пустая формула".into());
    }
    let mut p = Parser { toks, i: 0 };
    let e = p.expr()?;
    if p.i < p.toks.len() {
        return Err(format!("лишний текст с позиции {}", p.pos()));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str, t: f64) -> f64 {
        parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).eval(t)
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ev("1 + 2*3", 0.0), 7.0);
        assert_eq!(ev("(1+2)*3", 0.0), 9.0);
        assert_eq!(ev("2^3^2", 0.0), 512.0);
        assert_eq!(ev("-t^2", 3.0), -9.0);
        assert_eq!(ev("2**-1", 0.0), 0.5);
        assert_eq!(ev("10 - 4 - 3", 0.0), 3.0);
        assert_eq!(ev("8/4/2", 0.0), 1.0);
        assert_eq!(ev("1.5e2 + 1e-1", 0.0), 150.1);
        assert_eq!(ev("2t + 1", 4.0), 9.0);
        assert_eq!(ev("(t+1)(t-1)", 3.0), 8.0);
        assert!((ev("2pi t", 0.5) - std::f64::consts::PI).abs() < 1e-12);
        assert!((ev("40cos(t) + 3·2", 0.0) - 46.0).abs() < 1e-12);
    }

    #[test]
    fn functions() {
        assert!((ev("sin(pi/2)", 0.0) - 1.0).abs() < 1e-12);
        assert!((ev("atan2(1, 1)", 0.0) - std::f64::consts::FRAC_PI_4).abs() < 1e-12);
        assert_eq!(ev("max(t, 2)", 1.0), 2.0);
        assert!((ev("ln(e^2)", 0.0) - 2.0).abs() < 1e-12);
        assert_eq!(ev("sqrt(abs(-16))", 0.0), 4.0);
        assert!((ev("π", 0.0) - std::f64::consts::PI).abs() < 1e-12);
    }

    #[test]
    fn errors() {
        for s in ["", "1 +", "sin t", "foo(t)", "(t", "t)", "x", "2,5", "pow(t)", "1 # 2"] {
            assert!(parse(s).is_err(), "{s} должна быть ошибкой");
        }
    }
}
