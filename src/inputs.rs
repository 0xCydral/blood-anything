//! Makes inputs: edge values, literals found in the source files, and random draws. The same seed always
//! gives the same inputs, so the gate can tell whether a recorded case was dropped.

use crate::Res;
use crate::types::{Signature, Type, Value};
use crate::usage;
use serde_json::{Map, Value as Json};

/// SplitMix64: small, fixed forever, and good enough to pick test inputs.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        let i = self.below(v.len() as u64) as usize;
        v.get(i)
    }
}

/// Limits on what is generated, by path: `xs`, or `hit.power` for a field. List items use the list's path.
#[derive(Clone, Default)]
pub struct Domain(Map<String, Json>);

#[derive(Default)]
struct Limits {
    min: Option<Json>,
    max: Option<Json>,
    max_len: Option<u64>,
    finite: bool,
}

impl Domain {
    pub fn parse(j: Option<&Json>, sig: &Signature) -> Res<Domain> {
        let Some(j) = j else { return Ok(Domain::default()) };
        let o = j.as_object().ok_or_else(|| usage("\"domain\" must be an object".into()))?;
        let mut paths = Vec::new();
        for (n, t) in &sig.args {
            collect_paths(n, t, &mut paths);
        }
        for (path, limits) in o {
            // A mistyped limit would be ignored in silence, and the report would claim a domain nobody tested.
            let Some(ty) = paths.iter().find(|(p, _)| p == path).map(|(_, t)| *t) else {
                return Err(usage(format!("\"domain\" names `{path}`, which is not in the signature")));
            };
            let l = limits.as_object().ok_or_else(|| usage(format!("domain of `{path}` must be an object")))?;
            for (k, v) in l {
                let ok = match k.as_str() {
                    "min" | "max" => match leaf(ty) {
                        Type::Int { .. } => v.is_i64() || v.is_u64(),
                        Type::F32 | Type::F64 => v.is_number(),
                        _ => false,
                    },
                    "max_len" => v.is_u64(),
                    "finite" => v.is_boolean() && matches!(leaf(ty), Type::F32 | Type::F64),
                    _ => false,
                };
                if !ok {
                    return Err(usage(format!("domain of `{path}`: `{k}: {v}` does not fit its type")));
                }
            }
        }
        let d = Domain(o.clone());
        for (path, ty) in paths {
            if let Some((lo, hi)) = d.int_range(path.as_str(), leaf(ty))
                && lo > hi
            {
                return Err(usage(format!("domain of `{path}` is empty")));
            }
        }
        Ok(d)
    }

    fn at(&self, path: &str) -> Limits {
        let Some(l) = self.0.get(path) else { return Limits::default() };
        Limits {
            min: l.get("min").cloned(),
            max: l.get("max").cloned(),
            max_len: l.get("max_len").and_then(Json::as_u64),
            finite: l.get("finite") == Some(&Json::Bool(true)),
        }
    }

    fn int_range(&self, path: &str, ty: &Type) -> Option<(i128, i128)> {
        let (lo, hi) = ty.int_range()?;
        let l = self.at(path);
        let num = |j: Option<Json>| j.and_then(|j| j.as_i64().map(i128::from).or(j.as_u64().map(i128::from)));
        Some((num(l.min).map_or(lo, |m| m.max(lo)), num(l.max).map_or(hi, |m| m.min(hi))))
    }

    /// How many inputs the signature allows, when that is a small enough number to count.
    pub fn size(&self, sig: &Signature) -> Option<u128> {
        sig.args.iter().try_fold(1u128, |n, (name, t)| n.checked_mul(self.count(name, t)?))
    }

    fn count(&self, path: &str, ty: &Type) -> Option<u128> {
        match ty {
            Type::Bool => Some(2),
            Type::Int { .. } => self.int_range(path, ty).map(|(lo, hi)| (hi - lo + 1) as u128),
            Type::Maybe(t) => self.count(path, t)?.checked_add(1),
            Type::Record(_, f) => {
                f.iter().try_fold(1u128, |n, (name, t)| n.checked_mul(self.count(&format!("{path}.{name}"), t)?))
            }
            _ => None,
        }
    }

    pub fn describe(&self) -> String {
        if self.0.is_empty() { "none".into() } else { Json::Object(self.0.clone()).to_string() }
    }
}

fn leaf(t: &Type) -> &Type {
    match t {
        Type::List(t) | Type::Maybe(t) => leaf(t),
        t => t,
    }
}

fn collect_paths<'a>(path: &str, t: &'a Type, out: &mut Vec<(String, &'a Type)>) {
    out.push((path.to_string(), t));
    if let Type::Record(_, f) = leaf(t) {
        for (n, t) in f {
            collect_paths(&format!("{path}.{n}"), t, out);
        }
    }
}

/// Numbers and strings written in source code. Used as inputs, because a rare branch usually names its
/// value, and to spot recorded answers copied into a port.
#[derive(Clone, Default, Debug)]
pub struct Literals {
    pub ints: Vec<i128>,
    pub floats: Vec<f64>,
    pub strings: Vec<String>,
}

impl Literals {
    pub fn read(&mut self, src: &str) {
        let c: Vec<char> = src.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i].is_alphabetic() || c[i] == '_' {
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
            } else if c[i].is_ascii_digit() {
                let start = i;
                while i < c.len() {
                    let more = c[i].is_ascii_alphanumeric()
                        || c[i] == '_'
                        || (c[i] == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit))
                        || (matches!(c[i], '+' | '-') && matches!(c[i - 1], 'e' | 'E') && c[start..i].iter().all(|x| !matches!(x, 'x' | 'X')));
                    if !more {
                        break;
                    }
                    i += 1;
                }
                self.number(&c[start..i].iter().filter(|x| **x != '_').collect::<String>());
            } else if c[i] == '"' || c[i] == '\'' {
                let quote = c[i];
                let end = (i + 1..c.len()).take_while(|j| c[*j] != '\n').find(|j| c[*j] == quote && c[*j - 1] != '\\');
                if let Some(end) = end {
                    self.strings.push(c[i + 1..end].iter().collect());
                    // Digits inside a string are still worth trying, and hide nothing.
                    let inner: String = c[i + 1..end].iter().collect();
                    if inner.contains(|x: char| x.is_ascii_digit()) && !inner.contains(['"', '\'']) {
                        self.read(&inner);
                    }
                    i = end;
                }
                i += 1;
            } else {
                i += 1;
            }
        }
    }

    fn number(&mut self, s: &str) {
        let s = s.to_ascii_lowercase();
        let radix = [("0x", 16), ("0b", 2), ("0o", 8)].iter().find_map(|(p, r)| Some((s.strip_prefix(p)?, *r)));
        let mut body = radix.map_or(s.as_str(), |(b, _)| b);
        for suffix in ["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f32", "f64", "ull", "ll"] {
            let hex_digits = radix.is_some_and(|r| r.1 == 16) && suffix.starts_with('f');
            if !hex_digits && let Some(b) = body.strip_suffix(suffix) {
                body = b;
                break;
            }
        }
        if let Ok(n) = i128::from_str_radix(body, radix.map_or(10, |r| r.1)) {
            self.ints.push(n);
            self.floats.push(n as f64);
        } else if let Ok(x) = body.parse::<f64>() {
            self.floats.push(x);
        }
    }
}

pub struct Maker<'a> {
    pub sig: &'a Signature,
    pub domain: &'a Domain,
    pub literals: &'a Literals,
    pub rng: Rng,
}

impl Maker<'_> {
    /// First every edge value of every argument, each with random partners, then random cases.
    pub fn cases(&mut self, n: usize) -> Vec<Vec<Value>> {
        let mut out = Vec::new();
        let sig = self.sig;
        for (k, (name, ty)) in sig.args.iter().enumerate() {
            for edge in self.edges(name, ty) {
                if out.len() < n {
                    let mut case = self.case();
                    case[k] = edge;
                    out.push(case);
                }
            }
        }
        while out.len() < n {
            out.push(self.case());
        }
        out
    }

    pub fn case(&mut self) -> Vec<Value> {
        let sig = self.sig;
        sig.args.iter().map(|(n, t)| self.value(n, t)).collect()
    }

    /// A recorded case with one argument replaced.
    pub fn near(&mut self, case: &[Value]) -> Vec<Value> {
        let k = self.rng.below(case.len() as u64) as usize;
        let mut case = case.to_vec();
        let (name, ty) = &self.sig.args[k];
        case[k] = match (&case[k], ty) {
            (Value::Int(n), Type::Int { .. }) if self.rng.below(2) == 0 => {
                let (lo, hi) = self.domain.int_range(name, ty).unwrap_or((*n, *n));
                Value::Int((n + i128::from(self.rng.below(5)) - 2).clamp(lo, hi))
            }
            _ => self.value(name, ty),
        };
        case
    }

    /// A known case with one to three small changes somewhere inside it.
    pub fn tweaked(&mut self, case: &[Value]) -> Vec<Value> {
        let mut case = case.to_vec();
        for _ in 0..=self.rng.below(3) {
            let k = self.rng.below(case.len() as u64) as usize;
            let (name, ty) = &self.sig.args[k];
            case[k] = self.tweak(name, ty, &case[k]);
        }
        case
    }

    /// Gives one argument the value of another one, or a value next to it. Two random numbers are hardly ever equal, and
    /// `<` differs from `<=` only then.
    pub fn echo(&mut self, case: &mut [Value]) {
        let mut all: Vec<Value> = Vec::new();
        case.iter().for_each(|v| v.visit(&mut |v| all.push(v.clone())));
        let to = self.rng.below(all.len() as u64) as usize;
        let Some(old) = all.get(to) else { return };
        let same: Vec<usize> = (0..all.len()).filter(|i| *i != to && std::mem::discriminant(&all[*i]) == std::mem::discriminant(old)).collect();
        let Some(from) = self.rng.pick(&same).copied() else { return };
        let new = match (&all[from], self.rng.below(4)) {
            (Value::Int(n), 0) => Value::Int(n + 1),
            (Value::Int(n), 1) => Value::Int(n - 1),
            (v, _) => v.clone(),
        };
        let sig = self.sig;
        let (mut at, mut done) = (0, false);
        for ((name, ty), v) in sig.args.iter().zip(case) {
            self.put(name, ty, v, &new, to, &mut at, &mut done);
        }
    }

    /// Writes `new` over the leaf number `to`, if its limits allow the value.
    #[allow(clippy::too_many_arguments)]
    fn put(&self, path: &str, ty: &Type, v: &mut Value, new: &Value, to: usize, at: &mut usize, done: &mut bool) {
        match (v, ty) {
            (Value::List(v), Type::List(t)) => v.iter_mut().for_each(|x| self.put(path, t, x, new, to, at, done)),
            (Value::Record(v), Type::Record(_, f)) => v.iter_mut().zip(f).for_each(|(x, (n, t))| self.put(&format!("{path}.{n}"), t, x, new, to, at, done)),
            (Value::Maybe(Some(v)), Type::Maybe(t)) => self.put(path, t, v, new, to, at, done),
            (v, _) => {
                if *at == to && !*done {
                    *done = true;
                    let allowed = match new {
                        Value::Int(n) => self.domain.int_range(path, ty).is_some_and(|(lo, hi)| *n >= lo && *n <= hi),
                        Value::F64(x) => self.float_fits(path, *x),
                        Value::F32(x) => self.float_fits(path, f64::from(*x)),
                        Value::Str(s) => self.domain.at(path).max_len.is_none_or(|m| s.chars().count() as u64 <= m),
                        _ => matches!(ty, Type::Bool),
                    };
                    if allowed {
                        *v = new.clone();
                    }
                }
                *at += 1;
            }
        }
    }

    fn float_fits(&self, path: &str, x: f64) -> bool {
        let (lo, hi, finite) = self.float_limits(path);
        if x.is_finite() { x >= lo && x <= hi } else { !finite }
    }

    fn tweak(&mut self, path: &str, ty: &Type, v: &Value) -> Value {
        if self.rng.below(8) == 0 {
            return self.value(path, ty);
        }
        match (v, ty) {
            (Value::Int(n), _) => {
                let (lo, hi) = self.domain.int_range(path, ty).unwrap_or((*n, *n));
                let new = match self.rng.below(8) {
                    0 => n.saturating_mul(10),
                    1 => n / 10,
                    2 => -n,
                    k => n + i128::from(k) - 5,
                };
                Value::Int(new.clamp(lo, hi))
            }
            (Value::F64(x), _) => Value::F64(self.tweak_float(path, *x)),
            (Value::F32(x), _) => Value::F32(self.tweak_float(path, f64::from(*x)) as f32),
            (Value::Bool(b), _) => Value::Bool(!b),
            (Value::Str(s), _) => Value::Str(self.tweak_text(path, s)),
            (Value::List(v), Type::List(t)) => {
                let mut v = v.clone();
                let i = self.rng.below(v.len() as u64) as usize;
                match self.rng.below(6) {
                    _ if v.is_empty() => v.push(self.value(path, t)),
                    0 => drop(v.remove(i)),
                    1 => v.insert(i, v[i].clone()),
                    2 => v.push(self.value(path, t)),
                    3 => {
                        let j = self.rng.below(v.len() as u64) as usize;
                        v.swap(i, j);
                    }
                    _ => v[i] = self.tweak(path, t, &v[i]),
                }
                v.truncate(self.domain.at(path).max_len.unwrap_or(u64::MAX) as usize);
                Value::List(v)
            }
            (Value::Maybe(Some(v)), Type::Maybe(t)) if self.rng.below(4) > 0 => Value::Maybe(Some(Box::new(self.tweak(path, t, v)))),
            (Value::Maybe(Some(_)), _) => Value::Maybe(None),
            (Value::Record(r), Type::Record(_, f)) => {
                let (mut r, k) = (r.clone(), self.rng.below(f.len() as u64) as usize);
                r[k] = self.tweak(&format!("{path}.{}", f[k].0), &f[k].1, &r[k]);
                Value::Record(r)
            }
            _ => self.value(path, ty),
        }
    }

    fn tweak_float(&mut self, path: &str, x: f64) -> f64 {
        let (lo, hi, _) = self.float_limits(path);
        let new = match self.rng.below(7) {
            0 => -x,
            1 => x * 10.0,
            2 => x / 8.0,
            3 => x.next_up(),
            4 => x + 0.125,
            5 => x - 1.0,
            _ => x + 1.0,
        };
        if new.is_nan() { x } else { new.clamp(lo, hi) }
    }

    fn tweak_text(&mut self, path: &str, s: &str) -> String {
        const EXTRA: [char; 14] = ['0', '1', '7', '9', '-', '.', ',', ' ', '\n', 'a', 'Z', '=', '"', 'ñ'];
        let mut c: Vec<char> = s.chars().collect();
        let i = self.rng.below(c.len() as u64) as usize;
        let new = self.rng.pick(&EXTRA).copied().unwrap_or(' ');
        match self.rng.below(7) {
            0 => c.insert(i, new),
            1 => c.push(new),
            2 => c.extend(self.rng.pick(&self.literals.strings).into_iter().flat_map(|s| s.chars())),
            _ if c.is_empty() => c.push(new),
            3 => drop(c.remove(i)),
            4 => c.truncate(i),
            5 => {
                // A line once more, or the whole text.
                let line: Vec<char> = s.lines().nth(self.rng.below(s.lines().count() as u64) as usize).unwrap_or_default().chars().collect();
                if s.contains('\n') {
                    c.extend(line);
                    c.push('\n');
                } else {
                    c.extend(line);
                }
            }
            _ => c[i] = new,
        }
        c.truncate(self.domain.at(path).max_len.unwrap_or(4096) as usize);
        c.into_iter().collect()
    }

    fn edges(&mut self, path: &str, ty: &Type) -> Vec<Value> {
        match ty {
            Type::Int { .. } => self.int_edges(path, ty).into_iter().map(Value::Int).collect(),
            Type::F64 => self.float_edges(path).into_iter().map(Value::F64).collect(),
            Type::F32 => self.float_edges(path).into_iter().map(|x| Value::F32(x as f32)).collect(),
            Type::Bool => vec![Value::Bool(false), Value::Bool(true)],
            Type::Str => {
                let max = self.domain.at(path).max_len.unwrap_or(u64::MAX) as usize;
                // U+2163 and U+0345 are letters in some languages and none in others.
                let mut v: Vec<String> = ["", " ", "a", "0", "ñ", "é", "日本", "🩸", "ab\u{2163}c", "e\u{345}", "a\0b", "\n", "\"\\", "true"].map(String::from).into();
                v.push("x".repeat(24)); // one byte more than Blood keeps inline
                v.extend(self.literals.strings.iter().cloned());
                v.retain(|s| s.chars().count() <= max);
                v.into_iter().map(Value::Str).collect()
            }
            Type::List(t) => {
                let max = self.domain.at(path).max_len.unwrap_or(32);
                let mut v = vec![Value::List(vec![])];
                if max > 0 {
                    // Every edge value of the item, alone and beside an ordinary one.
                    for e in self.edges(path, t) {
                        if max > 1 {
                            let other = self.value(path, t);
                            v.push(Value::List(vec![other, e.clone()]));
                        }
                        v.push(Value::List(vec![e]));
                    }
                    v.push(Value::List((0..max).map(|_| self.value(path, t)).collect()));
                }
                v
            }
            Type::Maybe(t) => {
                let mut v = vec![Value::Maybe(None)];
                v.extend(self.edges(path, t).into_iter().map(|e| Value::Maybe(Some(Box::new(e)))));
                v
            }
            Type::Record(_, f) => {
                let mut v = Vec::new();
                for (k, (n, t)) in f.iter().enumerate() {
                    for e in self.edges(&format!("{path}.{n}"), t) {
                        let Value::Record(mut r) = self.value(path, ty) else { continue };
                        r[k] = e;
                        v.push(Value::Record(r));
                    }
                }
                v
            }
        }
    }

    fn int_edges(&self, path: &str, ty: &Type) -> Vec<i128> {
        let (lo, hi) = self.domain.int_range(path, ty).unwrap_or((0, 0));
        let mut v = vec![lo, lo + 1, hi, hi - 1, 0, 1, 2, 3, 7, 10, -1, -2];
        for p in [7, 8, 15, 16, 31, 32, 53, 63] {
            v.extend([(1i128 << p) - 1, 1i128 << p, (1i128 << p) + 1]);
        }
        for n in &self.literals.ints {
            v.extend([*n, n.saturating_add(1), n.saturating_sub(1)]);
        }
        let mut seen = std::collections::HashSet::new();
        v.retain(|n| *n >= lo && *n <= hi && seen.insert(*n));
        v
    }

    fn float_limits(&self, path: &str) -> (f64, f64, bool) {
        let l = self.domain.at(path);
        let num = |j: &Option<Json>| j.as_ref().and_then(Json::as_f64);
        let bounded = l.min.is_some() || l.max.is_some();
        (num(&l.min).unwrap_or(f64::MIN), num(&l.max).unwrap_or(f64::MAX), l.finite || bounded)
    }

    fn float_edges(&self, path: &str) -> Vec<f64> {
        let (lo, hi, finite) = self.float_limits(path);
        // 0.125 to 2.675 are ties, or look like one, when rounded to one or two decimals.
        let mut v = vec![0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1.5, 2.5, 0.125, 0.375, -0.125, 0.25, 0.75, 1.005, 2.675, 0.1, 1.0 / 3.0, 100.0, 1e-300, 5e-324, f64::MIN_POSITIVE];
        v.extend([1e16, 9007199254740993.0, 1e300, lo, hi, f64::NAN, f64::INFINITY, f64::NEG_INFINITY]);
        for x in &self.literals.floats {
            v.extend([*x, x.next_up(), x.next_down()]);
        }
        v.retain(|x| if x.is_finite() { *x >= lo && *x <= hi } else { !finite });
        v
    }

    fn value(&mut self, path: &str, ty: &Type) -> Value {
        match ty {
            Type::Int { .. } => {
                let edges = self.int_edges(path, ty);
                if self.rng.below(3) == 0 {
                    return Value::Int(self.rng.pick(&edges).copied().unwrap_or(0));
                }
                let (lo, hi) = self.domain.int_range(path, ty).unwrap_or((0, 0));
                // A random width first, so that small numbers are as likely as huge ones.
                let mask = u64::MAX >> self.rng.below(64);
                let n = i128::from(self.rng.next() & mask);
                let n = if self.rng.below(2) == 0 { n } else { -n };
                Value::Int(if n >= lo && n <= hi { n } else { lo + n.unsigned_abs() as i128 % (hi - lo + 1) })
            }
            Type::F64 => Value::F64(self.float(path)),
            Type::F32 => Value::F32(self.float(path) as f32),
            Type::Bool => Value::Bool(self.rng.below(2) == 1),
            Type::Str => {
                let max = self.domain.at(path).max_len.unwrap_or(24);
                let n = self.rng.below(max + 1);
                let chars: Vec<char> = "abcXYZ019 _-.,/ñ日🩸\u{2163}\u{345}\t".chars().collect();
                Value::Str((0..n).filter_map(|_| self.rng.pick(&chars).copied()).collect())
            }
            Type::List(t) => {
                let max = self.domain.at(path).max_len.unwrap_or(32);
                let n = self.rng.below(max + 1);
                Value::List((0..n).map(|_| self.value(path, t)).collect())
            }
            Type::Maybe(_) if self.rng.below(4) == 0 => Value::Maybe(None),
            Type::Maybe(t) => Value::Maybe(Some(Box::new(self.value(path, t)))),
            Type::Record(_, f) => Value::Record(f.iter().map(|(n, t)| self.value(&format!("{path}.{n}"), t)).collect()),
        }
    }

    fn float(&mut self, path: &str) -> f64 {
        let (lo, hi, _) = self.float_limits(path);
        let kind = self.rng.below(12);
        // Few edges here: one NaN in a list hides what the other items do.
        if kind == 0 {
            let edges = self.float_edges(path);
            return self.rng.pick(&edges).copied().unwrap_or(lo);
        }
        let x = match kind {
            1..=3 => (self.rng.unit() * 2e4).round() / 100.0,
            // Eighths are exact ties at two decimals, which other random floats almost never are.
            4 => (self.rng.unit() * 1600.0).round() / 8.0,
            5..=8 => self.rng.unit() * 100.0,
            _ => (self.rng.unit() * 2.0 - 1.0) * 10f64.powi(self.rng.below(24) as i32 - 8),
        };
        if x >= lo && x <= hi { x } else { (lo + self.rng.unit() * (hi / 2.0 - lo / 2.0) * 2.0).clamp(lo, hi) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sig(s: &str) -> Signature {
        Signature::parse(s, &Map::new(), "port").unwrap()
    }

    #[test]
    fn same_seed_same_cases_inside_the_domain() {
        let s = sig("(a: u64, xs: [f64], c: i8) -> u64");
        let d = Domain::parse(Some(&json!({"a": {"min": 5, "max": 900}, "xs": {"min": 0, "max": 2, "max_len": 3}})), &s).unwrap();
        let lits = Literals::default();
        let make = |seed| Maker { sig: &s, domain: &d, literals: &lits, rng: Rng(seed) }.cases(500);
        let cases = make(3);
        assert_eq!(format!("{cases:?}"), format!("{:?}", make(3)));
        assert_ne!(format!("{cases:?}"), format!("{:?}", make(4)));
        for case in &cases {
            assert!(matches!(case[0], Value::Int(5..=900)), "{case:?}");
            let Value::List(xs) = &case[1] else { panic!() };
            assert!(xs.len() <= 3 && xs.iter().all(|x| matches!(x, Value::F64(x) if (0.0..=2.0).contains(x))), "{case:?}");
        }
        assert!(cases.iter().any(|c| matches!(c[2], Value::Int(-128))));
    }

    #[test]
    fn small_changes_stay_in_the_domain_and_do_change() {
        let s = sig("(n: u8, xs: [f64], t: str, m: i32?) -> u8");
        let d = Domain::parse(Some(&json!({"n": {"max": 9}, "xs": {"min": 0, "max": 2, "max_len": 3}, "t": {"max_len": 5}})), &s).unwrap();
        let lits = Literals { strings: vec!["--long".into()], ..Literals::default() };
        let mut m = Maker { sig: &s, domain: &d, literals: &lits, rng: Rng(5) };
        let start = vec![Value::Int(8), Value::List(vec![Value::F64(1.5)]), Value::Str("a\nb".into()), Value::Maybe(None)];
        let made: Vec<_> = (0..800).map(|_| m.tweaked(&start)).collect();
        for case in &made {
            let [Value::Int(n), Value::List(xs), Value::Str(t), Value::Maybe(_)] = &case[..] else { panic!("{case:?}") };
            assert!(*n <= 9 && xs.len() <= 3 && t.chars().count() <= 5, "{case:?}");
            assert!(xs.iter().all(|x| matches!(x, Value::F64(x) if (0.0..=2.0).contains(x))), "{case:?}");
        }
        let different: std::collections::HashSet<String> = made.iter().map(|c| format!("{c:?}")).collect();
        assert!(different.len() > 400, "{}", different.len());
    }

    #[test]
    fn values_are_copied_between_arguments_and_stay_in_the_domain() {
        let s = sig("(a: u32, b: u32, xs: [f64], c: u8) -> u8");
        let d = Domain::parse(Some(&json!({"b": {"max": 1000}})), &s).unwrap();
        let lits = Literals::default();
        let mut m = Maker { sig: &s, domain: &d, literals: &lits, rng: Rng(9) };
        let (mut equal, mut next) = (0, 0);
        for _ in 0..600 {
            let mut case = vec![Value::Int(700), Value::Int(5), Value::List(vec![Value::F64(1.0), Value::F64(2.0)]), Value::Int(9)];
            m.echo(&mut case);
            let (Value::Int(a), Value::Int(b), Value::Int(c)) = (&case[0], &case[1], &case[3]) else { panic!("{case:?}") };
            assert!(*b <= 1000 && *c <= 255, "{case:?}");
            equal += usize::from(a == b);
            next += usize::from((a - b).abs() == 1);
        }
        assert!(equal > 20 && next > 20, "{equal} {next}");
    }

    #[test]
    fn literals_become_inputs() {
        let mut l = Literals::default();
        l.read("if n == 987_654_321u64 || n == 0xFF { \"ab 12\" } // don't 1.25e-3f64 'q' x7");
        assert_eq!(l.ints, [987654321, 255, 12]);
        assert!(l.floats.contains(&1.25e-3) && l.strings.contains(&"ab 12".to_string()));
        let s = sig("(n: u64) -> u64");
        let mut m = Maker { sig: &s, domain: &Domain::default(), literals: &l, rng: Rng(1) };
        assert!(m.cases(200).iter().any(|c| matches!(c[0], Value::Int(987654321))));
    }

    #[test]
    fn mistyped_domains_are_refused() {
        let s = sig("(n: u8, b: bool) -> u64");
        for d in [json!({"m": {"max": 1}}), json!({"n": {"maximum": 1}}), json!({"n": {"max": 1.5}}), json!({"n": {"min": 9, "max": 3}})] {
            assert!(Domain::parse(Some(&d), &s).is_err(), "{d}");
        }
        assert_eq!(Domain::parse(Some(&json!({"n": {"max": 9}})), &s).unwrap().size(&s), Some(20));
        assert_eq!(Domain::default().size(&sig("(x: f64) -> f64")), None);
    }
}
