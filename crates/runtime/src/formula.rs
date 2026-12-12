//! A small arithmetic language for formulas players type into a mod's
//! settings (`melee-accuracy`'s hit chance, `dex-crit`'s crit chance).
//!
//! Syntax: numbers, `+ - * /` (`x` also multiplies), parentheses, unary
//! minus, `min(a, b, ...)`, `max(a, b, ...)`, `floor(a)` and the variables
//! the mod names (any case). Math is done in floating point and rounded to
//! the nearest whole number at the end, so `(STR + DEX + 5) / 2 * 9` gives
//! 86 for 14 points, not 85; `floor(DEX / 10)` is the game's integer
//! division.

/// Longest formula accepted, in bytes.
const MAX_LEN: usize = 300;
/// Deepest nesting of parentheses, calls and unary minus accepted.
const MAX_DEPTH: usize = 32;
/// The result is clamped to this range before it is used.
const LIMIT: f64 = 100_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(f64),
    /// A variable, by its position in the names the formula was parsed with.
    Var(usize),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Min(Vec<Expr>),
    Max(Vec<Expr>),
    Floor(Box<Expr>),
}

/// A parsed formula.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula(Expr);

impl Formula {
    /// Parses `text`, whose variables are `vars` (upper case; matched in any
    /// case), the error says what is wrong and where.
    pub fn parse(text: &str, vars: &[&str]) -> Result<Formula, String> {
        if text.len() > MAX_LEN {
            return Err(format!("longer than {MAX_LEN} characters"));
        }
        let toks = lex(text)?;
        if toks.is_empty() {
            return Err("empty".into());
        }
        let mut p = Parser { toks, pos: 0, vars };
        let e = p.expr(0)?;
        match p.toks.get(p.pos) {
            None => Ok(Formula(e)),
            Some(t) => Err(format!("unexpected {} at the end", t.show())),
        }
    }

    /// The value for `v` (the variables' values, in the order of the names
    /// given to [`Formula::parse`]; a missing one is 0), rounded to the
    /// nearest whole number; `None` when it isn't a finite number (a
    /// division by zero).
    pub fn eval(&self, v: &[f64]) -> Option<i32> {
        let r = eval(&self.0, v);
        // Clamped well inside i32, so the cast is exact.
        r.is_finite().then(|| r.round().clamp(-LIMIT, LIMIT) as i32)
    }
}

fn eval(e: &Expr, v: &[f64]) -> f64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Var(i) => v.get(*i).copied().unwrap_or(0.0),
        Expr::Neg(a) => -eval(a, v),
        Expr::Floor(a) => eval(a, v).floor(),
        Expr::Bin(op, a, b) => {
            let (a, b) = (eval(a, v), eval(b, v));
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div => a / b,
            }
        }
        // NaN propagates: a broken argument makes the whole result unusable.
        Expr::Min(xs) => xs.iter().map(|x| eval(x, v)).fold(f64::INFINITY, |a, b| {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else {
                a.min(b)
            }
        }),
        Expr::Max(xs) => xs
            .iter()
            .map(|x| eval(x, v))
            .fold(f64::NEG_INFINITY, |a, b| {
                if a.is_nan() || b.is_nan() {
                    f64::NAN
                } else {
                    a.max(b)
                }
            }),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(Op),
    Open,
    Close,
    Comma,
}

impl Tok {
    fn show(&self) -> String {
        match self {
            Tok::Num(n) => format!("number {n}"),
            Tok::Ident(s) => format!("\"{s}\""),
            Tok::Op(Op::Add) => "\"+\"".into(),
            Tok::Op(Op::Sub) => "\"-\"".into(),
            Tok::Op(Op::Mul) => "\"*\"".into(),
            Tok::Op(Op::Div) => "\"/\"".into(),
            Tok::Open => "\"(\"".into(),
            Tok::Close => "\")\"".into(),
            Tok::Comma => "\",\"".into(),
        }
    }
}

fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b' ' | b'\t' => i += 1,
            b'+' | b'-' | b'*' | b'x' | b'X' | b'/' if !is_ident_at(b, i) => {
                out.push(Tok::Op(match c {
                    b'+' => Op::Add,
                    b'-' => Op::Sub,
                    b'/' => Op::Div,
                    _ => Op::Mul,
                }));
                i += 1;
            }
            b'(' => {
                out.push(Tok::Open);
                i += 1;
            }
            b')' => {
                out.push(Tok::Close);
                i += 1;
            }
            b',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                let n = &text[s..i];
                out.push(Tok::Num(
                    n.parse().map_err(|_| format!("bad number \"{n}\""))?,
                ));
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                out.push(Tok::Ident(text[s..i].to_ascii_uppercase()));
            }
            _ => {
                let ch = text[i..].chars().next().unwrap_or('?');
                return Err(format!("unexpected \"{ch}\""));
            }
        }
    }
    Ok(out)
}

/// Whether an `x` at `i` is the start of a word (a variable or function)
/// rather than a times sign: it is a times sign only when no letter, digit
/// or underscore follows it. `2x3`, `(a) x 10` and `STR x 2` multiply.
fn is_ident_at(b: &[u8], i: usize) -> bool {
    matches!(b[i], b'x' | b'X')
        && b.get(i + 1)
            .is_some_and(|&n| n.is_ascii_alphabetic() || n == b'_')
}

struct Parser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    vars: &'a [&'a str],
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    fn expect(&mut self, want: &Tok) -> Result<(), String> {
        match self.next() {
            Some(ref t) if t == want => Ok(()),
            Some(t) => Err(format!("expected {}, found {}", want.show(), t.show())),
            None => Err(format!("expected {} before the end", want.show())),
        }
    }

    /// expr := term (('+' | '-') term)*
    fn expr(&mut self, depth: usize) -> Result<Expr, String> {
        let mut e = self.term(depth)?;
        while let Some(Tok::Op(op @ (Op::Add | Op::Sub))) = self.peek().cloned() {
            self.pos += 1;
            e = Expr::Bin(op, Box::new(e), Box::new(self.term(depth)?));
        }
        Ok(e)
    }

    /// term := unary (('*' | '/') unary)*
    fn term(&mut self, depth: usize) -> Result<Expr, String> {
        let mut e = self.unary(depth)?;
        while let Some(Tok::Op(op @ (Op::Mul | Op::Div))) = self.peek().cloned() {
            self.pos += 1;
            e = Expr::Bin(op, Box::new(e), Box::new(self.unary(depth)?));
        }
        Ok(e)
    }

    /// unary := ('-' | '+') unary | atom
    fn unary(&mut self, depth: usize) -> Result<Expr, String> {
        if depth > MAX_DEPTH {
            return Err(format!("nested more than {MAX_DEPTH} deep"));
        }
        match self.peek() {
            Some(Tok::Op(Op::Sub)) => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary(depth + 1)?)))
            }
            Some(Tok::Op(Op::Add)) => {
                self.pos += 1;
                self.unary(depth + 1)
            }
            _ => self.atom(depth),
        }
    }

    /// atom := number | variable | func '(' expr (',' expr)* ')' | '(' expr ')'
    fn atom(&mut self, depth: usize) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(Expr::Num(n)),
            Some(Tok::Open) => {
                let e = self.expr(depth + 1)?;
                self.expect(&Tok::Close)?;
                Ok(e)
            }
            Some(Tok::Ident(name)) => {
                if let Some(i) = self.vars.iter().position(|v| v.eq_ignore_ascii_case(&name)) {
                    return Ok(Expr::Var(i));
                }
                if !matches!(name.as_str(), "MIN" | "MAX" | "FLOOR") {
                    return Err(format!(
                        "unknown name \"{name}\" (variables: {}; functions: min, max, floor)",
                        self.vars.join(", ")
                    ));
                }
                self.expect(&Tok::Open)?;
                let mut args = vec![self.expr(depth + 1)?];
                while self.peek() == Some(&Tok::Comma) {
                    self.pos += 1;
                    args.push(self.expr(depth + 1)?);
                }
                self.expect(&Tok::Close)?;
                Ok(match name.as_str() {
                    "MIN" => Expr::Min(args),
                    "MAX" => Expr::Max(args),
                    _ if args.len() == 1 => Expr::Floor(Box::new(args.remove(0))),
                    _ => return Err("floor takes one argument".into()),
                })
            }
            Some(t) => Err(format!("unexpected {}", t.show())),
            None => Err("unexpected end".into()),
        }
    }
}

/// A per-level setting: `n` whole numbers separated by commas (spaces
/// allowed), `"3, 4, 5, 6, 8"` for a skill's levels 1 to 5. The convention
/// for every per-level value in a mod's settings (a string setting whose
/// description lists the levels). The error says what is wrong.
pub fn levels(text: &str, n: usize) -> Result<Vec<i32>, String> {
    let out: Vec<i32> = text
        .split(',')
        .map(|t| {
            let t = t.trim();
            t.parse()
                .map_err(|_| format!("\"{t}\" is not a whole number"))
        })
        .collect::<Result<_, _>>()?;
    if out.len() != n {
        return Err(format!("{} numbers, needs {n} (one per level)", out.len()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VARS: [&str; 3] = ["STR", "DEX", "WSTAT"];

    fn ev(f: &str, v: &[f64]) -> Option<i32> {
        Formula::parse(f, &VARS).unwrap().eval(v)
    }

    #[test]
    fn precedence_and_functions() {
        let z = [0.0; 3];
        assert_eq!(ev("1 + 2 * 3", &z), Some(7));
        assert_eq!(ev("(1 + 2) * 3", &z), Some(9));
        assert_eq!(ev("10 - 4 - 3", &z), Some(3));
        assert_eq!(ev("-2 * -3", &z), Some(6));
        assert_eq!(ev("max(100, 2 * 30)", &z), Some(100));
        assert_eq!(ev("min(100, 2 * 30, 70)", &z), Some(60));
        assert_eq!(ev("2.5 * 3", &z), Some(8));
        assert_eq!(ev("2x3", &z), Some(6));
        assert_eq!(ev("str + Dex x 2 + wstat", &[1.0, 2.0, 3.0]), Some(8));
        // Rounded at the end, or floored on request.
        assert_eq!(ev("DEX / 10", &[0.0, 15.0]), Some(2));
        assert_eq!(ev("floor(DEX / 10)", &[0.0, 15.0]), Some(1));
        assert_eq!(ev("floor(-DEX / 10)", &[0.0, 15.0]), Some(-2));
        // A variable without a value is 0.
        assert_eq!(ev("WSTAT + 1", &[]), Some(1));
    }

    #[test]
    fn per_level_lists() {
        assert_eq!(levels("3, 4, 5, 6, 8", 5), Ok(vec![3, 4, 5, 6, 8]));
        assert_eq!(levels("-1,0, 2 ", 3), Ok(vec![-1, 0, 2]));
        assert!(levels("3, 4", 5).unwrap_err().contains("needs 5"));
        assert!(levels("3, x, 5", 3).unwrap_err().contains("\"x\""));
        assert!(levels("", 1).is_err());
        assert!(levels("1.5", 1).is_err());
    }

    #[test]
    fn broken_results_are_none() {
        let z = [0.0; 3];
        assert_eq!(ev("1 / 0", &z), None);
        assert_eq!(ev("0 / 0", &z), None);
        assert_eq!(ev("max(1, 0 / 0)", &z), None);
        assert_eq!(ev("99999999 * 99999999", &z), Some(100_000));
    }

    #[test]
    fn errors() {
        for bad in [
            "",
            "   ",
            "STR +",
            "(STR",
            "STR)",
            "LUCK * 10",
            "max(1, 2",
            "max 1",
            "1 2",
            "5 % 2",
            "1..2",
            "foo(1)",
            "floor(1, 2)",
        ] {
            assert!(Formula::parse(bad, &VARS).is_err(), "{bad:?} should fail");
        }
        assert!(
            Formula::parse("LUCK", &VARS)
                .unwrap_err()
                .contains("variables: STR, DEX, WSTAT")
        );
        let deep = format!("{}1{}", "(".repeat(40), ")".repeat(40));
        assert!(Formula::parse(&deep, &VARS).unwrap_err().contains("nested"));
        let negs = format!("{}1", "-".repeat(40));
        assert!(Formula::parse(&negs, &VARS).is_err());
        assert!(
            Formula::parse(&"1+".repeat(200), &VARS)
                .unwrap_err()
                .contains("longer")
        );
    }
}
