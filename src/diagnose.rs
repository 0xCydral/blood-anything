//! Looks at wrong answers and names the likely cause. It only speaks when most cases fit one pattern, and it
//! always says "likely": the pattern is a hint, not a finding.

use crate::hints;
use crate::types::Value;

pub struct Wrong {
    pub args: Vec<Value>,
    pub expected: Value,
    /// The port's answer, or how it failed.
    pub actual: Result<Value, String>,
}

pub struct Advice {
    pub cause: String,
    pub fix: String,
    pub at: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pattern {
    Rounding,
    LastDigits,
    Wrap(u32),
    Sign,
    ZeroSign,
    Nan,
    Order,
    Length,
    Text,
    Missing,
}

impl Pattern {
    fn advice(self) -> (String, &'static str) {
        let (cause, fix) = match self {
            Pattern::Rounding => ("rounding: the answers are 1 apart", "Check ties, and whether the original rounds down, up, to nearest or to even; `/` on integers cuts toward zero"),
            Pattern::LastDigits => ("float order: the answers differ only in the last digits", "Do the same operations in the same order as the original; do not regroup sums or replace a division by a multiplication"),
            Pattern::Wrap(bits) => return (format!("integer size: the answers differ by a multiple of 2^{bits}"), "Use the width the original uses, and convert where it does; `to_u32()` and the like drop the high bits"),
            Pattern::Sign => ("sign: the answers differ only in their sign", "Check signed against unsigned types, and `%` and `/` on negative numbers"),
            Pattern::ZeroSign => ("zero: 0.0 against -0.0", "Start sums as the original does, and keep the order of a multiplication by zero"),
            Pattern::Nan => ("NaN: one side gives NaN and the other a number", "Compare as the original does; `min`, `max` and `<` treat NaN differently in each language"),
            Pattern::Order => ("order: the same items in another order", "Keep the original's order; look at sorting ties and at walking over a map"),
            Pattern::Length => ("length: the lists differ in length", "Check the loop's first and last step, and which items are left out"),
            Pattern::Text => ("text: only inputs with non-English letters fail, or only such text differs", "Blood's `len` and indexes count bytes, not characters; also check which characters the original takes for letters"),
            Pattern::Missing => ("no value: one side gives a value and the other none", "Check when the original returns nothing"),
        };
        (cause.to_string(), fix)
    }
}

/// How one pair of answers differs, looking at the first place where they do.
fn pattern(want: &Value, got: &Value) -> Option<Pattern> {
    let exact = crate::types::FloatRule::Exact;
    match (want, got) {
        (Value::Int(a), Value::Int(b)) => {
            let d = (a - b).unsigned_abs();
            if d == 1 {
                Some(Pattern::Rounding)
            } else if *a == -b {
                Some(Pattern::Sign)
            } else {
                [32, 16, 8].into_iter().find(|bits| d % (1 << bits) == 0).map(Pattern::Wrap)
            }
        }
        (Value::F32(a), Value::F32(b)) => float(f64::from(*a), f64::from(*b), 1e-5),
        (Value::F64(a), Value::F64(b)) => float(*a, *b, 1e-12),
        (Value::Str(a), Value::Str(b)) => (!a.is_ascii() || !b.is_ascii()).then_some(Pattern::Text),
        (Value::Maybe(None), Value::Maybe(Some(_))) | (Value::Maybe(Some(_)), Value::Maybe(None)) => Some(Pattern::Missing),
        (Value::Maybe(Some(a)), Value::Maybe(Some(b))) => pattern(a, b),
        (Value::List(a), Value::List(b)) if a.len() != b.len() => Some(Pattern::Length),
        (Value::List(a), Value::List(b)) if a.len() > 1 => {
            let sorted = |v: &[Value]| {
                let mut v: Vec<String> = v.iter().map(|x| format!("{x:?}")).collect();
                v.sort();
                v
            };
            if sorted(a) == sorted(b) { Some(Pattern::Order) } else { first_difference(a, b, exact) }
        }
        (Value::List(a), Value::List(b)) | (Value::Record(a), Value::Record(b)) => first_difference(a, b, exact),
        _ => None,
    }
}

fn first_difference(a: &[Value], b: &[Value], rule: crate::types::FloatRule) -> Option<Pattern> {
    a.iter().zip(b).find(|(x, y)| !x.same(y, rule)).and_then(|(x, y)| pattern(x, y))
}

fn float(a: f64, b: f64, close: f64) -> Option<Pattern> {
    if a.is_nan() != b.is_nan() {
        Some(Pattern::Nan)
    } else if a == b {
        Some(Pattern::ZeroSign)
    } else if a == -b {
        Some(Pattern::Sign)
    } else if (a - b).abs() <= close * a.abs().max(b.abs()) {
        Some(Pattern::LastDigits)
    } else if (a - b).abs() == 1.0 {
        Some(Pattern::Rounding)
    } else {
        None
    }
}

fn has_foreign_text(args: &[Value]) -> bool {
    let mut found = false;
    args.iter().for_each(|a| a.visit(&mut |v| found |= matches!(v, Value::Str(s) if !s.is_ascii())));
    found
}

/// `names` are the argument names, in order.
pub fn advise(wrong: &[Wrong], names: &[&str]) -> Option<Advice> {
    if wrong.is_empty() {
        return None;
    }
    let most = |n: usize| n * 3 >= wrong.len() * 2;
    let failures: Vec<&String> = wrong.iter().filter_map(|w| w.actual.as_ref().err()).collect();
    let special = special_value(wrong, names);
    if most(failures.len()) {
        let text = failures[0];
        let (code, at) = hints::read(text);
        let (cause, fix) = if let Some(code) = code {
            (format!("{code}: Blood stopped the port"), hints::fix(&code)?)
        } else if text.contains("no answer within") {
            ("endless loop: the port did not finish".into(), "Check that every loop comes nearer to its end".into())
        } else if text.contains("SIGSYS") {
            ("the port tried to open a file, use the network or start a program".into(), "Remove it: a port only calculates".into())
        } else if text.contains("stack") || text.contains("SIGABRT") || text.contains("SIGSEGV") || text.contains("0xc00000fd") {
            ("the port's process died, most likely out of stack".into(), "Turn recursion into a loop".into())
        } else {
            return None;
        };
        return Some(Advice { cause: special.map_or(cause.clone(), |s| format!("{cause}, only when {s}")), fix, at });
    }
    let patterns: Vec<Option<Pattern>> = wrong.iter().map(|w| w.actual.as_ref().ok().and_then(|got| pattern(&w.expected, got))).collect();
    let count = |p: Pattern| patterns.iter().filter(|q| **q == Some(p)).count();
    let best = patterns.iter().flatten().copied().max_by_key(|p| count(*p)).filter(|p| most(count(*p)));
    let foreign = wrong.len() > 2 && wrong.iter().all(|w| has_foreign_text(&w.args));
    let (cause, fix) = match (best.or(foreign.then_some(Pattern::Text)), special) {
        (Some(p), None) => {
            let (cause, fix) = p.advice();
            (format!("likely {cause}"), fix)
        }
        (Some(p), Some(s)) => {
            let (cause, fix) = p.advice();
            (format!("likely {cause}; it fails only when {s}"), fix)
        }
        (None, Some(s)) => (format!("one special case: it fails only when {s}"), "Look for a branch on that value, in the port and in the original"),
        (None, None) => return None,
    };
    Some(Advice { cause, fix: fix.to_string(), at: None })
}

/// `amount = 48271906` when at least three wrong cases share that value and differ elsewhere.
fn special_value(wrong: &[Wrong], names: &[&str]) -> Option<String> {
    if wrong.len() < 3 {
        return None;
    }
    let text = |w: &Wrong, i: usize| match &w.args[i] {
        Value::Int(n) => Some(n.to_string()),
        Value::Str(s) => Some(format!("{s:?}")),
        _ => None,
    };
    names.iter().enumerate().find_map(|(i, name)| {
        let v = text(&wrong[0], i)?;
        let rare = !matches!(v.as_str(), "0" | "1");
        (rare && wrong.iter().all(|w| text(w, i).as_ref() == Some(&v))).then(|| format!("{name} = {v}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(cases: Vec<(Vec<Value>, Value, Result<Value, String>)>) -> Vec<Wrong> {
        cases.into_iter().map(|(args, expected, actual)| Wrong { args, expected, actual }).collect()
    }

    fn cause(pairs: Vec<(Value, Value)>) -> Option<String> {
        let w = pairs.into_iter().enumerate().map(|(i, (e, a))| (vec![Value::Int(i as i128 + 5)], e, Ok(a))).collect();
        advise(&wrong(w), &["n"]).map(|a| a.cause)
    }

    #[test]
    fn patterns_are_named_and_noise_is_not() {
        let i = Value::Int;
        let f = Value::F64;
        let has = |c: Option<String>, word: &str| assert!(c.as_ref().is_some_and(|c| c.contains(word)), "{word}: {c:?}");
        has(cause(vec![(i(4), i(5)), (i(10), i(11))]), "rounding");
        has(cause(vec![(i(1 << 33), i(0)), (i((1 << 32) + 7), i(7))]), "2^32");
        has(cause(vec![(f(0.3), f(0.1 + 0.2))]), "last digits");
        has(cause(vec![(f(0.0), f(-0.0))]), "-0.0");
        has(cause(vec![(f(f64::NAN), f(1.0))]), "NaN");
        has(cause(vec![(Value::List(vec![i(1), i(2)]), Value::List(vec![i(2), i(1)]))]), "order");
        has(cause(vec![(Value::List(vec![i(1)]), Value::List(vec![]))]), "length");
        assert_eq!(cause(vec![(i(100), i(7)), (i(4000), i(12)), (i(9), i(3000))]), None);
    }

    #[test]
    fn traps_loops_and_special_values_are_named() {
        let trap = || Err("trap: integer_overflow in port:port.fee at port/src/port.blood:5".to_string());
        let a = advise(&wrong(vec![(vec![Value::Int(9)], Value::Int(1), trap())]), &["n"]).unwrap();
        assert!(a.cause.starts_with("integer_overflow") && a.fix.contains("wrapping") && a.at.as_deref() == Some("port/src/port.blood:5"));
        let same = (0..3).map(|k| (vec![Value::Int(77), Value::Int(k)], Value::Int(1), Ok(Value::Int(500 * k + 9)))).collect();
        assert!(advise(&wrong(same), &["a", "b"]).unwrap().cause.contains("a = 77"));
    }
}
