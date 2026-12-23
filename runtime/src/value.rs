use std::{cmp::Ordering, rc::Rc};

#[derive(Clone, Debug)]
pub enum Val { N(f64), S(Rc<str>), B(bool) }

impl Val {
    pub fn s(s: impl AsRef<str>) -> Val { Val::S(s.as_ref().into()) }
    fn parse(&self) -> Option<f64> {
        match self {
            // NaN is not a number for comparison purposes: Scratch falls back
            // to comparing the strings "NaN" and the other side as text.
            Val::N(n) => if n.is_nan() { None } else { Some(*n) },
            Val::B(b) => Some(*b as u8 as f64),
            Val::S(s) => {
                let t = s.trim();
                if let Some(h) = t.strip_prefix("0x") { return u64::from_str_radix(h, 16).ok().map(|v| v as f64); }
                if t.eq_ignore_ascii_case("nan") || t.eq_ignore_ascii_case("inf") { return None; }
                t.parse().ok()
            }
        }
    }
    pub fn num(&self) -> f64 { self.parse().filter(|n| !n.is_nan()).unwrap_or(0.) }
    pub fn str(&self) -> Rc<str> {
        match self {
            Val::S(s) => s.clone(),
            Val::B(b) => if *b { "true".into() } else { "false".into() },
            Val::N(n) => {
                // Match JavaScript Number -> string: full digits below 1e21
                // (casting to i64 saturates at 2^63), exponent notation at
                // 1e21 and below 1e-6.
                if n.is_infinite() { if *n > 0. { "Infinity".into() } else { "-Infinity".into() } }
                else if *n == 0. { "0".into() }
                else if n.abs() >= 1e21 || n.abs() < 1e-6 {
                    let s = format!("{n:e}");
                    match s.split_once('e') {
                        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}").into(),
                        _ => s.into(),
                    }
                }
                // Rust Display prints the shortest round-trip digits without
                // exponent notation, matching JavaScript below 1e21.
                else if n.fract() == 0. { n.to_string().into() }
                else { n.to_string().into() }
            }
        }
    }
    pub fn truth(&self) -> bool {
        match self {
            Val::B(b) => *b,
            Val::N(n) => *n != 0. && !n.is_nan(),
            Val::S(s) => !(s.is_empty() || &**s == "0" || s.eq_ignore_ascii_case("false")),
        }
    }
    /// Comparação do Scratch: numérica se os dois forem números, senão texto sem diferenciar maiúsculas.
    pub fn cmp(&self, o: &Val) -> Ordering {
        match (self.parse(), o.parse()) {
            (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
            _ => self.str().to_lowercase().cmp(&o.str().to_lowercase()),
        }
    }
    pub fn from_json(v: &serde_json::Value) -> Val {
        use serde_json::Value as J;
        match v {
            J::Number(n) => Val::N(n.as_f64().unwrap_or(0.)),
            J::Bool(b) => Val::B(*b),
            J::String(s) => Val::s(s),
            J::Null => Val::s(""),
            o => Val::s(o.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;
    #[test]
    fn nan_does_not_compare_equal_to_numbers() {
        assert_ne!(Val::N(f64::NAN).cmp(&Val::N(0.)), Ordering::Equal);
        assert_eq!(Val::N(f64::NAN).cmp(&Val::s("NaN")), Ordering::Equal);
    }
    #[test]
    fn number_formatting_matches_javascript() {
        assert_eq!(&*Val::N(1e19).str(), "10000000000000000000");
        assert_eq!(&*Val::N(1e20).str(), "100000000000000000000");
        assert_eq!(&*Val::N(1e21).str(), "1e+21");
        assert_eq!(&*Val::N(1e-7).str(), "1e-7");
        assert_eq!(&*Val::N(-0.).str(), "0");
        assert_eq!(&*Val::N(1.5).str(), "1.5");
    }
}
