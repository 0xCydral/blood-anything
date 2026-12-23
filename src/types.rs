//! The types a port may use, their values, and the two ways a value travels: JSON to and from the
//! original, and packed little-endian bytes to and from the Blood library.

use crate::Res;
use crate::usage;
use serde_json::{Map, Value as Json, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Int { bits: u8, signed: bool },
    F32,
    F64,
    Bool,
    Str,
    List(Box<Type>),
    Maybe(Box<Type>),
    Record(String, Vec<(String, Type)>),
}

/// Integers are held as `i128`, which covers every integer type a signature can name.
#[derive(Clone, Debug)]
pub enum Value {
    Int(i128),
    F32(f32),
    F64(f64),
    Bool(bool),
    Str(String),
    List(Vec<Value>),
    Maybe(Option<Box<Value>>),
    Record(Vec<Value>),
}

#[derive(Clone, Debug)]
pub struct Signature {
    pub args: Vec<(String, Type)>,
    pub ret: Type,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FloatRule {
    /// Same bits. Any NaN equals any NaN; 0.0 and -0.0 differ.
    Exact,
    /// `|a - b| <= tolerance * max(|a|, |b|)`. NaN equals NaN, an infinity only itself, 0.0 equals -0.0.
    Relative(f64),
}

pub fn is_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Splits at top-level commas, leaving `[..]`, `{..}` and `(..)` whole.
fn split_commas(s: &str) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (0, 0, Vec::new());
    for (i, c) in s.char_indices() {
        match c {
            '[' | '{' | '(' => depth += 1,
            ']' | '}' | ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect()
}

fn fields(s: &str, records: &Map<String, Json>, package: &str, depth: u32) -> Res<Vec<(String, Type)>> {
    let mut out: Vec<(String, Type)> = Vec::new();
    for part in split_commas(s) {
        let (name, ty) = part
            .split_once(':')
            .ok_or_else(|| usage(format!("`{part}` needs the form `name: type`")))?;
        let name = name.trim();
        if !is_name(name) || out.iter().any(|(n, _)| n == name) {
            return Err(usage(format!("`{name}` is not a usable or unique name (lower case, digits, _)")));
        }
        out.push((name.to_string(), parse_type(ty, records, package, depth)?));
    }
    Ok(out)
}

fn parse_type(s: &str, records: &Map<String, Json>, package: &str, depth: u32) -> Res<Type> {
    let s = s.trim();
    if depth > 8 {
        return Err(usage(format!("type `{s}` is nested too deeply, or a record contains itself")));
    }
    if let Some(inner) = s.strip_suffix('?') {
        return match parse_type(inner, records, package, depth + 1)? {
            Type::Maybe(_) => Err(usage("`T??` cannot be written in JSON: null would mean two things".into())),
            t => Ok(Type::Maybe(Box::new(t))),
        };
    }
    if let Some(inner) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return Ok(Type::List(Box::new(parse_type(inner, records, package, depth + 1)?)));
    }
    let int = |bits, signed| Ok(Type::Int { bits, signed });
    match s {
        "u8" => int(8, false),
        "u16" => int(16, false),
        "u32" => int(32, false),
        "u64" => int(64, false),
        "i8" => int(8, true),
        "i16" => int(16, true),
        "i32" => int(32, true),
        "i64" => int(64, true),
        "f32" => Ok(Type::F32),
        "f64" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "str" => Ok(Type::Str),
        _ => {
            let body = records
                .get(s)
                .and_then(Json::as_str)
                .ok_or_else(|| usage(format!("unknown type `{s}`; records go in \"records\"")))?;
            let plain = s.starts_with(|c: char| c.is_ascii_uppercase())
                && s.chars().all(|c| c.is_ascii_alphanumeric());
            if !plain {
                return Err(usage(format!("record name `{s}` must look like `Hit`")));
            }
            let f = fields(body, records, package, depth + 1)?;
            if f.is_empty() {
                return Err(usage(format!("record `{s}` has no fields")));
            }
            Ok(Type::Record(format!("{package}.{s}"), f))
        }
    }
}

impl Signature {
    /// Reads `(a: u64, xs: [f64]) -> f64`. Record types are looked up in `records`.
    /// `package` is the Blood package that defines the records.
    pub fn parse(s: &str, records: &Map<String, Json>, package: &str) -> Res<Signature> {
        let bad = || usage(format!("signature `{s}` must look like `(a: u64, xs: [f64]) -> f64`"));
        let (args, ret) = s.split_once("->").ok_or_else(bad)?;
        let args = args.trim().strip_prefix('(').and_then(|a| a.strip_suffix(')')).ok_or_else(bad)?;
        let args = fields(args, records, package, 0)?;
        if args.is_empty() {
            return Err(usage("the function needs at least one argument".into()));
        }
        Ok(Signature { args, ret: parse_type(ret, records, package, 0)? })
    }
}

impl Type {
    pub fn parse(s: &str, records: &Map<String, Json>, package: &str) -> Res<Type> {
        parse_type(s, records, package, 0)
    }

    /// The type of a value that owns its memory, as Blood writes it outside a parameter list.
    pub fn blood_owned(&self) -> String {
        match self {
            Type::Int { bits, signed } => format!("{}{bits}", if *signed { "i" } else { "u" }),
            Type::F32 => "f32".into(),
            Type::F64 => "f64".into(),
            Type::Bool => "bool".into(),
            Type::Str => "str".into(),
            Type::List(t) => format!("Vec<{}>", t.blood_owned()),
            Type::Maybe(t) => format!("Option<{}>", t.blood_owned()),
            Type::Record(name, _) => name.clone(),
        }
    }

    /// The type as a parameter: a list is borrowed as a slice.
    pub fn blood_param(&self) -> String {
        match self {
            Type::List(t) => format!("[{}]", t.blood_owned()),
            t => t.blood_owned(),
        }
    }

    pub fn int_range(&self) -> Option<(i128, i128)> {
        match self {
            Type::Int { bits, signed: false } => Some((0, (1i128 << bits) - 1)),
            Type::Int { bits, signed: true } => Some((-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)),
            _ => None,
        }
    }
}

fn float_json(x: f64) -> Json {
    if x.is_nan() {
        json!("NaN")
    } else if x.is_infinite() {
        json!(if x > 0.0 { "Infinity" } else { "-Infinity" })
    } else {
        json!(x)
    }
}

fn float_from_json(j: &Json) -> Option<f64> {
    match j {
        Json::Number(n) => n.as_f64(),
        Json::String(s) => match s.as_str() {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        },
        _ => None,
    }
}

impl Value {
    pub fn to_json(&self, ty: &Type) -> Json {
        match (self, ty) {
            (Value::Int(n), _) => u64::try_from(*n).map_or_else(|_| json!(*n as i64), |u| json!(u)),
            (Value::F32(x), _) => float_json(f64::from(*x)),
            (Value::F64(x), _) => float_json(*x),
            (Value::Bool(b), _) => json!(b),
            (Value::Str(s), _) => json!(s),
            (Value::List(v), Type::List(t)) => v.iter().map(|x| x.to_json(t)).collect(),
            (Value::Maybe(Some(v)), Type::Maybe(t)) => v.to_json(t),
            (Value::Maybe(_), _) => Json::Null,
            (Value::Record(v), Type::Record(_, f)) => {
                Json::Object(v.iter().zip(f).map(|(x, (n, t))| (n.clone(), x.to_json(t))).collect())
            }
            _ => unreachable!("a value is always made for its own type"),
        }
    }

    /// Reads a value strictly: a number out of range, a missing field or an extra field is an error, never a guess.
    pub fn from_json(j: &Json, ty: &Type) -> Result<Value, String> {
        let bad = || format!("{j} is not a {}", ty.blood_owned());
        Ok(match ty {
            Type::Int { .. } => {
                let n = j.as_u64().map(i128::from).or(j.as_i64().map(i128::from)).ok_or_else(bad)?;
                let (lo, hi) = ty.int_range().ok_or_else(bad)?;
                if n < lo || n > hi {
                    return Err(bad());
                }
                Value::Int(n)
            }
            Type::F32 => {
                let x = float_from_json(j).ok_or_else(bad)?;
                let y = x as f32;
                if x.is_finite() && f64::from(y) != x {
                    return Err(format!("{j} does not fit an f32 exactly; the original must answer in f32"));
                }
                Value::F32(y)
            }
            Type::F64 => Value::F64(float_from_json(j).ok_or_else(bad)?),
            Type::Bool => Value::Bool(j.as_bool().ok_or_else(bad)?),
            Type::Str => Value::Str(j.as_str().ok_or_else(bad)?.to_string()),
            Type::List(t) => {
                let v = j.as_array().ok_or_else(bad)?;
                Value::List(v.iter().map(|x| Value::from_json(x, t)).collect::<Result<_, _>>()?)
            }
            Type::Maybe(_) if j.is_null() => Value::Maybe(None),
            Type::Maybe(t) => Value::Maybe(Some(Box::new(Value::from_json(j, t)?))),
            Type::Record(_, f) => {
                let o = j.as_object().ok_or_else(bad)?;
                if o.len() != f.len() {
                    return Err(bad());
                }
                let read = |(n, t): &(String, Type)| Value::from_json(o.get(n).ok_or_else(bad)?, t);
                Value::Record(f.iter().map(read).collect::<Result<_, _>>()?)
            }
        })
    }

    pub fn pack(&self, ty: &Type, out: &mut Vec<u8>) {
        match (self, ty) {
            (Value::Int(n), Type::Int { bits, .. }) => {
                out.extend_from_slice(&n.to_le_bytes()[..usize::from(*bits / 8)]);
            }
            (Value::F32(x), _) => out.extend_from_slice(&x.to_le_bytes()),
            (Value::F64(x), _) => out.extend_from_slice(&x.to_le_bytes()),
            (Value::Bool(b), _) => out.push(u8::from(*b)),
            (Value::Str(s), _) => {
                out.extend_from_slice(&(s.len() as u32).to_le_bytes());
                out.extend_from_slice(s.as_bytes());
            }
            (Value::List(v), Type::List(t)) => {
                out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                v.iter().for_each(|x| x.pack(t, out));
            }
            (Value::Maybe(None), _) => out.push(0),
            (Value::Maybe(Some(v)), Type::Maybe(t)) => {
                out.push(1);
                v.pack(t, out);
            }
            (Value::Record(v), Type::Record(_, f)) => v.iter().zip(f).for_each(|(x, (_, t))| x.pack(t, out)),
            _ => unreachable!("a value is always made for its own type"),
        }
    }

    /// Takes one value off the front of `b`. `None` when the bytes are not a value of this type.
    pub fn unpack(b: &mut &[u8], ty: &Type) -> Option<Value> {
        fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (head, tail) = b.split_at_checked(n)?;
            *b = tail;
            Some(head)
        }
        fn len(b: &mut &[u8]) -> Option<usize> {
            Some(u32::from_le_bytes(take(b, 4)?.try_into().ok()?) as usize)
        }
        Some(match ty {
            Type::Int { bits, signed } => {
                let raw = take(b, usize::from(*bits / 8))?;
                let fill = if *signed && raw.last()? & 0x80 != 0 { 0xff } else { 0 };
                let mut wide = [fill; 16];
                wide[..raw.len()].copy_from_slice(raw);
                Value::Int(i128::from_le_bytes(wide))
            }
            Type::F32 => Value::F32(f32::from_le_bytes(take(b, 4)?.try_into().ok()?)),
            Type::F64 => Value::F64(f64::from_le_bytes(take(b, 8)?.try_into().ok()?)),
            Type::Bool => match take(b, 1)?[0] {
                0 => Value::Bool(false),
                1 => Value::Bool(true),
                _ => return None,
            },
            Type::Str => {
                let n = len(b)?;
                Value::Str(std::str::from_utf8(take(b, n)?).ok()?.to_string())
            }
            Type::List(t) => {
                let n = len(b)?;
                let mut v = Vec::with_capacity(n.min(b.len()));
                for _ in 0..n {
                    v.push(Value::unpack(b, t)?);
                }
                Value::List(v)
            }
            Type::Maybe(t) => match take(b, 1)?[0] {
                0 => Value::Maybe(None),
                1 => Value::Maybe(Some(Box::new(Value::unpack(b, t)?))),
                _ => return None,
            },
            Type::Record(_, f) => {
                Value::Record(f.iter().map(|(_, t)| Value::unpack(b, t)).collect::<Option<_>>()?)
            }
        })
    }

    pub fn same(&self, other: &Value, rule: FloatRule) -> bool {
        let float = |a: f64, b: f64| match rule {
            _ if a.is_nan() || b.is_nan() => a.is_nan() && b.is_nan(),
            FloatRule::Exact => a.to_bits() == b.to_bits(),
            FloatRule::Relative(_) if a.is_infinite() || b.is_infinite() => a == b,
            FloatRule::Relative(tol) => (a - b).abs() <= tol * a.abs().max(b.abs()),
        };
        let all = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y, rule));
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            // Widening an f32 keeps its value exactly, so one comparison serves both widths.
            (Value::F32(a), Value::F32(b)) => float(f64::from(*a), f64::from(*b)),
            (Value::F64(a), Value::F64(b)) => float(*a, *b),
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) | (Value::Record(a), Value::Record(b)) => all(a, b),
            (Value::Maybe(None), Value::Maybe(None)) => true,
            (Value::Maybe(Some(a)), Value::Maybe(Some(b))) => a.same(b, rule),
            _ => false,
        }
    }

    /// Calls `f` on every number and string inside.
    pub fn visit(&self, f: &mut impl FnMut(&Value)) {
        match self {
            Value::List(v) | Value::Record(v) => v.iter().for_each(|x| x.visit(f)),
            Value::Maybe(Some(v)) => v.visit(f),
            _ => f(self),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records() -> Map<String, Json> {
        json!({"Hit": "power: f64, crit: bool", "Loop": "next: [Loop]"}).as_object().unwrap().clone()
    }

    #[test]
    fn signature_round_trip_through_json_and_bytes() {
        let sig = Signature::parse("(n: i16, xs: [f64], h: Hit?, s: str) -> [Hit]", &records(), "port").unwrap();
        let args = json!([-300, [1.5, "NaN", -0.0, "-Infinity"], {"power": 5e-324, "crit": true}, "añb"]);
        for ((_, ty), j) in sig.args.iter().zip(args.as_array().unwrap()) {
            let v = Value::from_json(j, ty).unwrap();
            let mut bytes = Vec::new();
            v.pack(ty, &mut bytes);
            let mut rest = &bytes[..];
            let back = Value::unpack(&mut rest, ty).unwrap();
            assert!(rest.is_empty() && back.same(&v, FloatRule::Exact));
            assert_eq!(back.to_json(ty).to_string(), j.to_string());
        }
        assert_eq!(sig.args[1].1.blood_param(), "[f64]");
        assert_eq!(sig.ret.blood_owned(), "Vec<port.Hit>");
    }

    #[test]
    fn bad_types_and_values_are_refused() {
        for s in ["(a: u65) -> u8", "(a u8) -> u8", "() -> u8", "(a: u8, a: u8) -> u8", "(a: Loop) -> u8", "(a: u8??) -> u8"] {
            assert!(Signature::parse(s, &records(), "port").is_err(), "{s}");
        }
        let u8t = Type::Int { bits: 8, signed: false };
        for j in [json!(256), json!(-1), json!(1.5), json!("1"), json!(null)] {
            assert!(Value::from_json(&j, &u8t).is_err(), "{j}");
        }
        assert!(Value::from_json(&json!(0.1), &Type::F32).is_err());
        assert!(Value::unpack(&mut &[2u8][..], &Type::Bool).is_none());
        assert!(Value::unpack(&mut &[255u8, 255, 255, 255][..], &Type::List(Box::new(u8t))).is_none());
    }

    #[test]
    fn floats_compare_as_documented() {
        let f = Value::F64;
        let rel = FloatRule::Relative(1e-9);
        assert!(f(f64::NAN).same(&f(-f64::NAN), FloatRule::Exact));
        assert!(!f(0.0).same(&f(-0.0), FloatRule::Exact));
        assert!(f(0.0).same(&f(-0.0), rel));
        assert!(!f(1.0).same(&f(1.0 + f64::EPSILON), FloatRule::Exact));
        assert!(f(1.0).same(&f(1.0 + 1e-10), rel) && !f(1.0).same(&f(1.0 + 1e-8), rel));
        assert!(!f(f64::INFINITY).same(&f(f64::MAX), rel) && !f(f64::NAN).same(&f(1.0), rel));
        assert!(!f(0.0).same(&f(1e-300), rel));
    }
}
