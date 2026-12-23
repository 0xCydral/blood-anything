//! Changes one small thing at a time in Blood source, and marks the places that must be reached. It works on tokens, read
//! as the compiler's own lexer reads them, so spacing and line breaks hide nothing. It does not have to understand
//! everything: a change or a marker the compiler refuses is counted and named.

use std::collections::BTreeMap;

/// A place that inputs must reach: the body of a function, a branch, a loop, an arm of `match` or `catch`, a closure.
#[derive(Debug, Clone)]
pub struct Block {
    pub file: String,
    pub line: usize,
    /// The line of source that opens it.
    pub text: String,
    /// The place around it, as an index into the same list.
    pub outer: Option<usize>,
    /// Where its marker goes.
    at: usize,
    end: usize,
    /// An arm without braces gets them together with the marker.
    bare: bool,
    /// The body of a function.
    function: bool,
}

/// One planted mistake.
#[derive(Debug, Clone)]
pub struct Mistake {
    pub file: String,
    pub line: usize,
    /// "`<` to `<=`"
    pub what: String,
    pub block: Option<usize>,
    /// 0 for what decides, 1 for constants, 2 for calculation and steps left out, 3 for the rest.
    pub rank: u8,
    from: usize,
    to: usize,
    new: String,
}

pub struct Source {
    pub files: BTreeMap<String, String>,
    pub blocks: Vec<Block>,
    pub mistakes: Vec<Mistake>,
    /// Printed by the marker of block 0. A new number for every run, so that no code can print it by itself.
    mark: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Number,
    /// The opening and the closing quote are tokens of their own when code stands between them.
    Text,
    Char,
    Sign,
}

#[derive(Debug, Clone, Copy)]
struct Token {
    kind: Kind,
    from: usize,
    to: usize,
    /// It is the first on its line.
    fresh: bool,
}

const SIGNS: [&str; 34] = [
    "<<=", ">>=", "..=", "...", "=>", "->", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "??", "..", "${", "(", ")", "[", "]", "{", "}", ",", ".",
    ";",
];

/// Splits the source. Code inside `${..}` is split like any other, between a `${` and a `}`.
fn tokens(src: &str) -> Vec<Token> {
    let b = src.as_bytes();
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out: Vec<Token> = Vec::new();
    // One entry per string we are inside of: how many `{` are open in its `${..}`.
    let mut holes: Vec<u32> = Vec::new();
    let (mut i, mut fresh) = (0, true);
    // Reads a string from just behind its opening quote, up to the closing one or the next `${`. True: it goes on.
    let text = |mut i: usize| -> (usize, bool) {
        while i < b.len() {
            match b[i] {
                b'\\' => i += 1,
                b'"' => return (i + 1, false),
                b'$' if at(i + 1) == b'{' => return (i, true),
                _ => {}
            }
            i += 1;
        }
        (b.len(), false)
    };
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            fresh = true;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && at(i + 1) == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let from = i;
        let mut push = |kind, to| out.push(Token { kind, from, to, fresh: std::mem::take(&mut fresh) });
        // r"..", r#".."#: nothing is special inside.
        let hashes = if c == b'r' { b[i + 1..].iter().take_while(|c| **c == b'#').count() } else { 0 };
        if c == b'r' && at(i + 1 + hashes) == b'"' {
            let close = format!("\"{}", "#".repeat(hashes));
            i = src[i + 2 + hashes..].find(&close).map_or(b.len(), |n| i + 2 + hashes + n + close.len());
            push(Kind::Text, i);
        } else if c == b'"' || (matches!(c, b'b' | b'c') && at(i + 1) == b'"') {
            let (to, more) = text(i + if c == b'"' { 1 } else { 2 });
            i = to;
            push(Kind::Text, i);
            if more {
                out.push(Token { kind: Kind::Sign, from: i, to: i + 2, fresh: false });
                holes.push(0);
                i += 2;
            }
        } else if c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != b'\'' && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            while !src.is_char_boundary(i) {
                i += 1;
            }
            push(Kind::Char, i);
        } else if c.is_ascii_digit() {
            while word(at(i)) {
                i += 1;
            }
            // `pair.1.0` is two indexes, and `0..9` a range.
            let index = from > 0 && b[from - 1] == b'.' && !(from > 1 && b[from - 2] == b'.');
            if !index && at(i) == b'.' && at(i + 1).is_ascii_digit() {
                i += 1;
                while word(at(i)) {
                    i += 1;
                }
            }
            if matches!(at(i), b'+' | b'-') && matches!(b[i - 1], b'e' | b'E') && !src[from..i].starts_with("0x") && at(i + 1).is_ascii_digit() {
                i += 1;
                while word(at(i)) {
                    i += 1;
                }
            }
            push(Kind::Number, i);
        } else if word(c) {
            if c == b'r' && at(i + 1) == b'#' {
                i += 2;
            }
            while word(at(i)) {
                i += 1;
            }
            push(Kind::Word, i);
        } else {
            let sign = SIGNS.iter().find(|s| b[i..].starts_with(s.as_bytes()));
            i += sign.map_or_else(|| src[i..].chars().next().map_or(1, char::len_utf8), |s| s.len());
            push(Kind::Sign, i);
            match (c, holes.last_mut()) {
                (b'{', Some(n)) => *n += 1,
                (b'}', Some(0)) => {
                    holes.pop();
                    // Back in the string.
                    let (to, more) = text(i);
                    out.push(Token { kind: Kind::Text, from: i, to, fresh: false });
                    i = to;
                    if more {
                        out.push(Token { kind: Kind::Sign, from: i, to: i + 2, fresh: false });
                        holes.push(0);
                        i += 2;
                    }
                }
                (b'}', Some(n)) => *n -= 1,
                _ => {}
            }
        }
    }
    out
}

/// Words that end nothing: a sign behind one of them has no left side.
const OPENERS: [&str; 24] = [
    "return", "in", "if", "else", "while", "for", "match", "is", "let", "loop", "try", "catch", "fail", "break", "assert", "move", "mut", "where", "requires", "ensures", "defer", "errdefer", "from",
    "provide",
];
const BINARY: [&str; 34] = [
    "==", "!=", "<", ">", "<=", ">=", "&&", "||", "+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "..", "..=", "??", "->", ".",
];
const PLAIN: [&str; 14] = ["u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f32", "f64", "bool", "str", "view", "usize"];
/// Methods and functions that do nearly the same.
const TWINS: [(&str, &str); 12] = [
    ("round", "round_ties_even"),
    ("min", "max"), ("first", "last"), ("starts_with", "ends_with"), ("upper", "lower"), ("is_some", "is_none"), ("floor", "ceil"), ("any", "all"), ("trim_start", "trim_end"), ("is_ok", "is_err"),
    ("push_front", "push_back"), ("split_once", "rsplit_once"),
];

struct Reader<'a> {
    src: &'a str,
    t: Vec<Token>,
    /// The partner of every bracket; its own index when it has none.
    pair: Vec<usize>,
    /// Around types, not between numbers.
    angle: Vec<bool>,
    /// The innermost bracket around each token.
    around: Vec<Option<usize>>,
}

impl<'a> Reader<'a> {
    fn new(src: &'a str) -> Reader<'a> {
        let t = tokens(src);
        let n = t.len();
        let mut r = Reader { src, t, pair: (0..n).collect(), angle: vec![false; n], around: vec![None; n] };
        let mut open: Vec<usize> = Vec::new();
        for i in 0..n {
            if r.t[i].kind == Kind::Sign && matches!(r.s(i), ")" | "]" | "}")
                && let Some(o) = open.pop()
            {
                r.pair[o] = i;
                r.pair[i] = o;
            }
            r.around[i] = open.last().copied();
            if r.t[i].kind == Kind::Sign && matches!(r.s(i), "(" | "[" | "{" | "${") {
                open.push(i);
            }
        }
        for i in 0..n {
            if !r.angle[i] && r.is(i, "<") {
                r.find_type(i);
            }
        }
        r
    }

    fn s(&self, i: usize) -> &'a str {
        self.t.get(i).map_or("", |t| &self.src[t.from..t.to])
    }

    fn is(&self, i: usize, sign: &str) -> bool {
        self.t.get(i).is_some_and(|t| t.kind != Kind::Text && t.kind != Kind::Char) && self.s(i) == sign
    }

    fn word(&self, i: usize) -> Option<&'a str> {
        self.t.get(i).filter(|t| t.kind == Kind::Word).map(|_| self.s(i))
    }

    /// Whether a value can end at this token.
    fn ends_value(&self, i: usize) -> bool {
        match self.t[i].kind {
            Kind::Word => !self.opens_value(i),
            Kind::Number | Kind::Text | Kind::Char => true,
            Kind::Sign => self.angle[i] || matches!(self.s(i), ")" | "]" | "}" | "?"),
        }
    }

    /// `Vec<u8>`, `decode<Config>(..)`. When that cannot be told from two comparisons, it is taken for comparisons: planted
    /// in a type, the compiler refuses the change.
    fn find_type(&mut self, i: usize) {
        if i == 0 || self.t[i - 1].kind != Kind::Word || self.t[i - 1].to != self.t[i].from {
            return;
        }
        let (mut depth, mut j, mut commas) = (1i32, i + 1, 0);
        let mut angles = vec![i];
        while depth > 0 {
            if j >= self.t.len() {
                return;
            }
            match (self.t[j].kind, self.s(j)) {
                (Kind::Word, w) => {
                    let path = self.is(j + 1, ".");
                    if !(path || w == "_" || PLAIN.contains(&w) || w.starts_with(|c: char| c.is_ascii_uppercase())) {
                        return;
                    }
                }
                (Kind::Number, _) | (Kind::Sign, "." | "(" | ")" | "[" | "]" | ";" | "?" | "->" | ":" | "+") => {}
                (Kind::Sign, ",") => commas += i32::from(depth == 1),
                (Kind::Sign, "<") => {
                    depth += 1;
                    angles.push(j);
                }
                (Kind::Sign, ">" | ">=") => {
                    depth -= 1;
                    angles.push(j);
                }
                (Kind::Sign, ">>") => {
                    depth -= 2;
                    angles.push(j);
                }
                _ => return,
            }
            j += 1;
        }
        let lower = !self.s(i - 1).starts_with(|c: char| c.is_ascii_uppercase());
        // `Map<str, f64>= Map.new()` closes and assigns in one sign.
        let goes_on = !self.is(j - 1, ">=") && self.t.get(j).is_some_and(|t| match t.kind {
            Kind::Word => !t.fresh && !["needs", "fails", "where", "requires", "ensures", "for", "from"].contains(&self.s(j)),
            Kind::Number | Kind::Text | Kind::Char => !t.fresh,
            Kind::Sign => false,
        });
        if goes_on || (lower && commas > 0 && self.is(j, "(")) {
            return;
        }
        angles.into_iter().for_each(|a| self.angle[a] = true);
    }

    /// Whether a new statement starts at this token, as far as the line breaks tell.
    fn starts_statement(&self, i: usize) -> bool {
        if i == 0 || self.is(i - 1, ";") || self.is(i - 1, "{") {
            return true;
        }
        let sign = |j: usize| self.t[j].kind == Kind::Sign && !self.angle[j] && BINARY.contains(&self.s(j));
        // `.None` can start a line, and so can a chained `.trim()`.
        let chained = self.is(i, ".") && self.word(i + 1).is_some_and(|w| w.starts_with(|c: char| c.is_ascii_lowercase()));
        let begins = self.is(i, "-") || (self.is(i, ".") && !chained);
        let tied = matches!(self.word(i), Some("else" | "catch" | "needs" | "fails" | "requires" | "ensures" | "where"));
        self.t[i].fresh && !tied && (begins || !sign(i)) && !sign(i - 1) && !self.is(i - 1, ",") && !self.is(i - 1, "(")
    }

    /// The word that decides what the braces opened at `i` hold, going left to the start of the statement.
    fn header(&self, i: usize) -> Option<&'a str> {
        const WORDS: [&str; 22] = [
            "fn", "if", "else", "while", "for", "loop", "try", "match", "catch", "struct", "enum", "trait", "impl", "test", "provide", "defer", "errdefer", "service", "extern", "union", "bench", "type",
        ];
        // Outside a declaration these are names like any other: `if union { .. }`.
        const DECLARES: [&str; 10] = ["struct", "enum", "trait", "impl", "test", "service", "extern", "union", "bench", "type"];
        let mut j = i;
        while j > 0 && !self.starts_statement(j) {
            j -= 1;
            if self.pair[j] < j {
                // Only the lists of a function's head stand between a keyword and its braces.
                if self.is(j, "}") && !matches!(self.word(self.pair[j].wrapping_sub(1)), Some("needs" | "fails" | "ensures" | "provide")) {
                    return None;
                }
                j = self.pair[j];
                continue;
            }
            if self.is(j, "=>") || self.is(j, ",") || self.is(j, "{") || self.is(j, "(") || self.is(j, "[") || self.is(j, "${") {
                return None;
            }
            if let Some(w) = self.word(j).filter(|w| WORDS.contains(w) && !self.is(j.wrapping_sub(1), "."))
                && (!DECLARES.contains(&w) || self.declares(j))
                && (w != "catch" || (j + 1 == i && j > 0 && self.ends_value(j - 1)))
            {
                // `impl Eq for Line { .. }`
                let start = (0..=j).rev().find(|k| self.starts_statement(*k)).unwrap_or(0);
                let implements = w == "for" && (start..j).any(|k| self.word(k) == Some("impl") && self.declares(k));
                return Some(if implements { "impl" } else { w });
            }
        }
        None
    }

    /// Whether the word at `j` opens a declaration: outside of all braces, with nothing but `pub` and `@..` in front.
    fn declares(&self, mut j: usize) -> bool {
        if self.around[j].is_some() {
            return false;
        }
        while !self.starts_statement(j) {
            j -= 1;
            if self.is(j, ")") {
                j = self.pair[j];
            } else if !(self.is(j, "@") || self.is(j.wrapping_sub(1), "@") || matches!(self.word(j), Some("pub" | "priv" | "linear" | "extern"))) {
                return false;
            }
        }
        true
    }

    /// Whether a value can still follow this word, so that a `-` behind it is a sign and not a difference.
    fn opens_value(&self, i: usize) -> bool {
        let w = self.s(i);
        // These three can be names as well. As a name one stands where a value begins.
        let name = matches!(w, "in" | "from" | "where") && (self.starts_statement(i) || (self.t[i - 1].kind == Kind::Sign && !self.ends_value(i - 1)) || (self.t[i - 1].kind == Kind::Word && self.opens_value(i - 1)));
        OPENERS.contains(&w) && !name
    }

    /// The first token at this level, from `i` on, for which `stop` holds, or the bracket that ends the level.
    fn until(&self, mut i: usize, stop: impl Fn(usize) -> bool) -> usize {
        while i < self.t.len() && !stop(i) && !(self.pair[i] < i) {
            i = if self.pair[i] > i { self.pair[i] + 1 } else { i + 1 };
        }
        i
    }
}

fn line_of(src: &str, at: usize) -> usize {
    src.as_bytes()[..at].iter().filter(|b| **b == b'\n').count() + 1
}

impl Source {
    /// `files` are the package's sources without its test files.
    pub fn read(files: BTreeMap<String, String>, seed: u64) -> Source {
        let mark = 1_000_000_000_000 + (seed % 10_000_000_000_000) as usize * 100_000;
        let mut s = Source { files, blocks: vec![], mistakes: vec![], mark };
        for (file, src) in s.files.clone() {
            let r = Reader::new(&src);
            let first = s.blocks.len();
            let idle = s.find_blocks(&file, &r);
            s.nest(first);
            s.find_mistakes(&file, &r, &idle, first);
        }
        s
    }

    /// Fills `blocks` and says which tokens stand in tests.
    fn find_blocks(&mut self, file: &str, r: &Reader) -> Vec<bool> {
        let mut idle = vec![false; r.t.len()];
        for i in 0..r.t.len() {
            if r.is(i, "{") && r.header(i) == Some("test") {
                idle[i.saturating_sub(2)..=r.pair[i].max(i)].fill(true);
            }
        }
        for i in 0..r.t.len() {
            if idle[i] || !r.is(i, "{") || r.pair[i] <= i + 1 {
                continue;
            }
            let close = r.pair[i];
            let before = i.checked_sub(1);
            // The lists `needs { .. }`, `fails { .. }`, `provide { .. } ..`.
            // `if needs { .. }` is about a variable of that name.
            let list = before.is_some_and(|j| match r.word(j) {
                Some("provide" | "ensures") => true,
                Some("needs" | "fails") => r.header(j) == Some("fn"),
                _ => false,
            });
            if list {
                continue;
            }
            let mut add = |at: usize, end: usize, sign: usize, bare: bool, function: bool| {
                let line = line_of(r.src, r.t[sign].from);
                let text = r.src.lines().nth(line - 1).unwrap_or_default().trim().to_string();
                self.blocks.push(Block { file: file.into(), line, text, outer: None, at, end, bare, function });
            };
            let word = r.header(i);
            let arrow = |k: usize| r.is(k, "=>");
            match word {
                Some("match" | "catch") => {
                    let mut k = r.until(i + 1, arrow);
                    while k < close {
                        let body = k + 1;
                        // An arm ends at a comma or where the next line starts another one.
                        let end = r.until(body, |j| r.is(j, ",") || (j > body && r.starts_statement(j)));
                        // `=> {` is found by itself, and `_ => ?` passes the failure on.
                        let braces = r.is(body, "{") && r.pair[body] + 1 == end;
                        if body < end && !braces && !(end == body + 1 && r.is(body, "?")) {
                            add(r.t[body].from, r.t[end - 1].to, k, true, false);
                        }
                        k = r.until(end + usize::from(r.is(end, ",")), arrow);
                    }
                }
                Some("struct" | "enum" | "trait" | "impl" | "service" | "extern" | "union" | "type") => {}
                Some(w) => add(r.t[i].to, r.t[close].from, i, false, w == "fn"),
                None => {
                    let name = before.filter(|j| r.t[*j].kind == Kind::Word && !r.starts_statement(i));
                    let k = r.until(i + 1, arrow);
                    if k < close && !before.is_some_and(|j| r.is(j, "=>")) {
                        // A closure: the marker goes behind its arrow.
                        if k + 1 < close {
                            add(r.t[k].to, r.t[close].from, k, false, false);
                        }
                    } else if name.is_none_or(|j| r.s(j).starts_with(|c: char| c.is_ascii_lowercase()) && !r.is(j.wrapping_sub(1), ".")) {
                        // A block that stands for a value. After a name with a capital it is a record.
                        add(r.t[i].to, r.t[close].from, i, false, false);
                    }
                }
            }
        }
        idle
    }

    /// Finds the place around every place.
    fn nest(&mut self, first: usize) {
        self.blocks[first..].sort_by_key(|b| (b.at, std::cmp::Reverse(b.end)));
        for i in first..self.blocks.len() {
            let (at, end) = (self.blocks[i].at, self.blocks[i].end);
            self.blocks[i].outer = (first..i).rev().find(|o| self.blocks[*o].at <= at && self.blocks[*o].end >= end);
        }
    }

    fn find_mistakes(&mut self, file: &str, r: &Reader, idle: &[bool], first: usize) {
        let mut found: Vec<(usize, usize, String, String, u8)> = Vec::new();
        let mut add = |from: usize, to: usize, new: String, what: String, rank: u8| found.push((from, to, new, what, rank));
        let short = |from: usize, to: usize| -> String {
            let text = r.src[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
            if text.chars().count() > 50 { text.chars().take(47).chain("...".chars()).collect() } else { text }
        };
        for i in 0..r.t.len() {
            if idle[i] {
                continue;
            }
            let (t, s) = (r.t[i], r.s(i));
            let left = i > 0 && r.ends_value(i - 1) && !(r.t[i].fresh && r.starts_statement(i));
            let mut to = |new: &str, rank: u8| add(t.from, t.to, format!(" {new} "), format!("`{s}` to `{new}`"), rank);
            match t.kind {
                Kind::Sign if r.angle[i] => {}
                Kind::Sign => match s {
                    "<" => to("<=", 0),
                    ">" => to(">=", 0),
                    "<=" => to("<", 0),
                    ">=" => to(">", 0),
                    "==" => to("!=", 0),
                    "!=" => to("==", 0),
                    "&&" => to("||", 0),
                    "||" => to("&&", 0),
                    ".." if left && r.t.get(i + 1).is_some_and(|n| n.kind != Kind::Sign || r.is(i + 1, "(")) => to("..=", 0),
                    "..=" => to("..", 0),
                    "!" => add(t.from, t.to, String::new(), format!("`!` left out before `{}`", r.s(i + 1)), 0),
                    "+=" => to("-=", 2),
                    "-=" | "*=" | "%=" => to("+=", 2),
                    "/=" => to("*=", 2),
                    "&=" => to("|=", 2),
                    "|=" | "^=" => to("&=", 2),
                    "<<=" => to(">>=", 2),
                    ">>=" => to("<<=", 2),
                    "+" if left => to("-", 2),
                    "-" if left => to("+", 2),
                    "-" => add(t.from, t.to, " ".into(), format!("`-` left out before `{}`", r.s(i + 1)), 1),
                    "*" if left => to("+", 2),
                    "/" if left => to("*", 2),
                    "%" if left => to("/", 2),
                    "<<" => to(">>", 2),
                    ">>" => to("<<", 2),
                    "&" if left => to("|", 2),
                    "|" if left => to("&", 2),
                    "^" if left => to("&", 2),
                    // A value for the case that there is none. A constant there is changed like any other.
                    "??" => {
                        let end = r.until(i + 1, |j| {
                            [",", ";", "&&", "||", "??", "==", "!=", "<", ">", "<=", ">=", "+", "-", "*", "/", "%"].contains(&r.s(j)) && j > i + 1 && !r.angle[j] || (j > i + 1 && r.starts_statement(j))
                        });
                        if end > i + 2 {
                            let (a, b) = (r.t[i + 1].from, r.t[end - 1].to);
                            add(a, b, format!("{{ assert false; {} }}", &r.src[a..b]), format!("`?? {}` stops", short(a, b)), 3);
                        }
                    }
                    "(" if i > 0 && r.pair[i] > i + 1 && (r.t[i - 1].kind == Kind::Word || r.angle[i - 1]) && !(r.t[i - 1].kind == Kind::Word && r.opens_value(i - 1)) => {
                        let close = r.pair[i];
                        let comma = r.until(i + 1, |j| r.is(j, ","));
                        let more = r.until(comma + 1, |j| r.is(j, ","));
                        let named = r.until(i + 1, |j| r.is(j, ":")) < close;
                        if comma < close && more == close && comma + 1 < close && !named && r.header(i) != Some("fn") {
                            let (a, b) = ((r.t[i + 1].from, r.t[comma - 1].to), (r.t[comma + 1].from, r.t[close - 1].to));
                            let (x, y) = (&r.src[a.0..a.1], &r.src[b.0..b.1]);
                            if x != y {
                                add(a.0, b.1, format!("{y}, {x}"), format!("`{}({})`: the two arguments exchanged", r.s(i - 1), short(a.0, b.1)), 3);
                            }
                        }
                    }
                    _ => {}
                },
                Kind::Word => match s {
                    "true" => add(t.from, t.to, "false".into(), "`true` to `false`".into(), 0),
                    "false" => add(t.from, t.to, "true".into(), "`false` to `true`".into(), 0),
                    "if" | "while" => {
                        // Without a comparison the condition has nothing else to change.
                        let end = r.until(i + 1, |j| r.is(j, "{") || r.is(j, "=>"));
                        let decides = |j: &usize| {
                            matches!(r.s(*j), "<" | ">" | "<=" | ">=" | "==" | "!=" | "&&" | "||" | "!") && r.t[*j].kind == Kind::Sign && !r.angle[*j] || matches!(r.word(*j), Some("is" | "let" | "true" | "false"))
                        };
                        if end > i + 1 && end < r.t.len() && !(i + 1..end).any(|j| decides(&j)) {
                            let (a, b) = (r.t[i + 1].from, r.t[end - 1].to);
                            add(a, b, format!("!({})", &r.src[a..b]), format!("`{}` to its opposite", short(a, b)), 0);
                        }
                    }
                    // `xs.all(..)`, and `xs.all { x => .. }` as well.
                    _ if r.is(i + 1, "(") || (r.is(i + 1, "{") && i > 0 && r.is(i - 1, ".")) => {
                        for (a, b) in TWINS {
                            if let Some(new) = if s == a { Some(b) } else if s == b { Some(a) } else { None } {
                                add(t.from, t.to, new.into(), format!("`{s}` to `{new}`"), 2);
                            }
                        }
                    }
                    _ => {}
                },
                Kind::Number => {
                    for new in near_numbers(s) {
                        add(t.from, t.to, new.clone(), format!("`{s}` to `{new}`"), 1);
                    }
                }
                Kind::Char => {
                    let new = next_char(s);
                    add(t.from, t.to, new.clone(), format!("`{s}` to `{new}`"), 1);
                }
                // Only where the text ends: a piece before `${` ends without a quote.
                Kind::Text if s.ends_with(['"', '#']) && (s.len() > 1 || i > 0) => {
                    let quote = t.from + s.rfind('"').unwrap_or(0);
                    if !r.is(i + 1, "${") && (quote > t.from || r.is(i.wrapping_sub(1), "}")) {
                        add(quote, quote, "~".into(), format!("a `~` added to the end of {}", short(t.from, t.to)), 3);
                    }
                }
                Kind::Text => {}
            }
        }
        // Statements that do something, left out.
        for i in 0..r.t.len() {
            let in_braces = r.around[i].is_some_and(|o| r.is(o, "{"));
            let after_arrow = i > 0 && r.is(i - 1, "=>");
            if idle[i] || !in_braces || !(r.starts_statement(i) || after_arrow) || (after_arrow && r.is(i, "{")) {
                continue;
            }
            let end = r.until(i, |j| r.is(j, ";") || r.is(j, "=>") || r.is(j, ",") || (j > i && r.starts_statement(j)));
            if end <= i || r.is(end, "=>") {
                continue;
            }
            let word = r.word(i);
            let assigns = r.until(i, |j| matches!(r.s(j), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=") && r.t[j].kind == Kind::Sign) < end;
            let last = if r.is(end - 1, "?") { end.saturating_sub(2) } else { end - 1 };
            let calls = r.is(last, ")") && last > i;
            let leaves = matches!(word, Some("return" | "continue" | "break" | "fail"));
            let other = matches!(word, Some("let" | "if" | "else" | "while" | "for" | "match" | "assert" | "fn" | "pub" | "priv" | "const" | "loop" | "try" | "defer" | "errdefer" | "dbg" | "type")) || !(word.is_some() || r.is(i, "("));
            if leaves || (!other && (assigns || calls)) {
                let (a, b) = (r.t[i].from, r.t[end - 1].to);
                let lines = "\n".repeat(r.src[a..b].matches('\n').count());
                // An arm still needs something to its right.
                add(a, b, if after_arrow { format!("{{}}{lines}") } else { lines }, format!("`{}` left out", short(a, b)), 2);
            }
        }
        found.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        for (from, to, new, what, rank) in found {
            let block = (first..self.blocks.len()).rev().find(|b| self.blocks[*b].at <= from && self.blocks[*b].end >= to);
            self.mistakes.push(Mistake { file: file.into(), line: line_of(r.src, from), what, block, rank, from, to, new });
        }
    }

    /// At most `most` mistakes: first all that change a decision, then constants, then calculation, then the rest. What does
    /// not fit is left out evenly.
    pub fn choose<'a>(from: &[&'a Mistake], most: usize) -> Vec<&'a Mistake> {
        let mut out = Vec::new();
        for rank in 0..4 {
            let of: Vec<&&Mistake> = from.iter().filter(|m| m.rank == rank).collect();
            let take = of.len().min(most - out.len());
            out.extend((0..take).map(|i| *of[i * of.len() / take]));
        }
        out
    }

    /// Functions in which there was nothing to change, so that nothing is known about them.
    pub fn silent(&self) -> Vec<String> {
        let inside = |m: &Mistake, b: &Block| m.file == b.file && b.at <= m.from && m.to <= b.end;
        self.blocks.iter().filter(|b| b.function && !self.mistakes.iter().any(|m| inside(m, b))).map(|b| format!("{}:{}", b.file, b.line)).collect()
    }

    /// The file with this mistake in it.
    pub fn planted(&self, m: &Mistake) -> String {
        let src = &self.files[&m.file];
        format!("{}{}{}", &src[..m.from], m.new, &src[m.to..])
    }

    /// Every file with a marker at the start of the given blocks, on a line of its own.
    pub fn marked(&self, blocks: &[usize]) -> BTreeMap<String, String> {
        let mut out = self.files.clone();
        let mut pieces: Vec<(&str, usize, String)> = Vec::new();
        for b in blocks {
            let block = &self.blocks[*b];
            let open = if block.bare { " {" } else { "" };
            pieces.push((&block.file, block.at, format!("{open}\ndbg({}u64)\n", self.mark + b)));
            if block.bare {
                pieces.push((&block.file, block.end, "\n}".into()));
            }
        }
        pieces.sort_by_key(|p| std::cmp::Reverse(p.1));
        for (file, at, piece) in pieces {
            if let Some(text) = out.get_mut(file) {
                text.insert_str(at, &piece);
            }
        }
        out
    }

    /// The marked block nearest above a line of a marked file.
    pub fn marker_above(&self, marked: &str, line: usize) -> Option<usize> {
        marked.lines().take(line).filter_map(|l| l.strip_prefix("dbg(")?.strip_suffix("u64)")?.parse::<usize>().ok()?.checked_sub(self.mark)).last()
    }

    /// Which markers were printed.
    pub fn heard(&self, text: &str) -> Vec<usize> {
        let mut v: Vec<usize> = text.lines().filter_map(|l| l.rsplit(": ").next()?.trim().parse::<usize>().ok()?.checked_sub(self.mark)).filter(|b| *b < self.blocks.len()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

/// One more and one less, in the same way of writing: `5` to `6` and `4`, `0x1Fu8` to `0x20u8` and `0x1Eu8`, `1.5e3` to
/// `2.5e3` and `0.5e3`. Below 0 there is nothing: a sign in front is a token of its own.
fn near_numbers(s: &str) -> Vec<String> {
    let radix = match s.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => 16,
        Some("0b") => 2,
        Some("0o") => 8,
        _ => 10,
    };
    let start = if radix == 10 { 0 } else { 2 };
    let digits = s[start..].find(|c: char| !(c.is_digit(radix) || c == '_')).map_or(s.len(), |n| start + n);
    let Ok(n) = u128::from_str_radix(&s[start..digits].replace('_', ""), radix) else { return vec![] };
    let write = |n: u128| match radix {
        16 => format!("0x{n:X}{}", &s[digits..]),
        2 => format!("0b{n:b}{}", &s[digits..]),
        8 => format!("0o{n:o}{}", &s[digits..]),
        _ => format!("{n}{}", &s[digits..]),
    };
    n.checked_add(1).into_iter().chain(n.checked_sub(1)).map(write).collect()
}

/// `'0'` to `'1'`. For anything but a plain character, `'x'`.
fn next_char(s: &str) -> String {
    match s.as_bytes() {
        [b'\'', c, b'\''] if c.is_ascii_graphic() && !matches!(c + 1, b'\'' | b'\\' | 127) => format!("'{}'", (c + 1) as char),
        _ => "'x'".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(src: &str) -> Source {
        Source::read(BTreeMap::from([("src/a.blood".to_string(), src.to_string())]), 7)
    }

    /// The code inside a function, and what is planted on each line of it, counted from 1.
    fn plants(body: &str) -> Vec<String> {
        source(&format!("fn f(a: u64, b: u64) -> u64 {{ {body}\n}}\n")).mistakes.iter().map(|m| m.what.clone()).collect()
    }

    fn places(src: &str) -> Vec<(usize, Option<usize>)> {
        source(src).blocks.iter().map(|b| (b.line, b.outer)).collect()
    }

    const SRC: &str = r##"namespace a

const LIMIT: u64 = 5

pub struct Line { pub n: u64 }

/// If a < b { nothing } here counts.
pub fn a(n: u64, xs: [u8]) -> str needs { std.sys.Fs } fails { std.sys.IoError } {
    let v: Vec<u8> = Vec.new()
    if n > LIMIT && xs.len() == 0 { return "big ${n + 1}, {x" }
    for x in xs { total += x }
    let l = Line { n: 7 }
    if xs.is_empty() { std.sys.Stdio.eprintln("no '\"' < 3") } else {}
    match n {
        1 => { "one" }
        _ => "many",
    }
}

test "t" { assert a(9) == "x" }
"##;

    #[test]
    fn places_are_found_and_marked() {
        assert_eq!(places(SRC), [(8, None), (10, Some(0)), (11, Some(0)), (13, Some(0)), (15, Some(0)), (16, Some(0))]);
        let s = source(SRC);
        let marked = &s.marked(&[0, 1, 5])["src/a.blood"];
        assert!(marked.contains(&format!("&& xs.len() == 0 {{\ndbg({}u64)\n return", s.mark + 1)), "{marked}");
        assert!(marked.contains(&format!("_ =>  {{\ndbg({}u64)\n\"many\"\n}},", s.mark + 5)), "{marked}");
        let line = marked.lines().position(|l| l.contains("many")).unwrap() + 1;
        assert_eq!(s.marker_above(marked, line), Some(5));
        let said = |b: usize| format!("src/a.blood:9: {}\n", s.mark + b);
        assert_eq!(s.heard(&(said(4) + "x: 12\n" + &said(1) + &said(1) + "src/a.blood:1: 900000002\n")), [1, 4]);
        assert_ne!(s.mark, Source::read(BTreeMap::new(), 8).mark);
    }

    #[test]
    fn arms_closures_and_blocks_are_places_too() {
        // One line each: arms without braces, with a guard, over two lines; catch; a closure; a block as a value; a body in text.
        let list = places("fn f(n: u64) -> u64 {\n let a = match n { 1 => 5, 2 if n > 1 => g(3, 4), _ => 0 }\n let b = match n {\n  1 =>\n   7\n  .Some(x) => x\n  _ => { 8 }\n }\n let c = try { h()? } catch { std.Bad { .. } => 1\n  _ => ? }\n xs.sort_by { p, q => p.cmp(q) }\n let d = { n }\n \"${if n > 1 { 2 } else { 3 }}\"\n provide { std.sys.MemFs } { k() }\n Line { n: 1 }\n}\n");
        let lines: Vec<usize> = list.iter().map(|l| l.0).collect();
        assert_eq!(lines, [1, 2, 2, 2, 4, 6, 7, 9, 9, 11, 12, 13, 13, 14]);
    }

    #[test]
    fn names_that_are_also_words_hide_nothing() {
        for name in ["union", "type", "service", "bench", "needs", "fails", "from", "in", "where", "catch", "impl", "test", "struct"] {
            let src = format!("pub fn f(a: u64) -> u64 {{\n let {name} = a > 3\n if {name} {{ return 5 }}\n while {name} {{ g() }}\n a\n}}\n");
            assert_eq!(places(&src).iter().map(|l| l.0).collect::<Vec<_>>(), [1, 3, 4], "{name}");
            assert!(source(&src).mistakes.iter().any(|m| m.line == 3 && m.what == "`5` to `6`"), "{name}");
        }
        let src = "@derive(Eq) pub struct A { n: u64 }\npub enum B { C, D { n: u64 } }\nimpl E for A { fn f() -> u64 { 1 } }\npub fn g() -> u64 needs { S } fails { T } { 2 }\ntest \"x\" { assert 1 == 1 }\n";
        assert_eq!(places(src).iter().map(|l| l.0).collect::<Vec<_>>(), [3, 4]);
    }

    #[test]
    fn mistakes_change_code_and_nothing_else() {
        let s = source(SRC);
        let all: Vec<(usize, &str)> = s.mistakes.iter().map(|m| (m.line, m.what.as_str())).collect();
        for want in [
            (3, "`5` to `6`"), (10, "`>` to `>=`"), (10, "`&&` to `||`"), (10, "`==` to `!=`"), (10, "`+` to `-`"), (10, "`1` to `2`"), (11, "`+=` to `-=`"), (11, "`total += x` left out"),
            (12, "`7` to `8`"), (13, "`xs.is_empty()` to its opposite"), (15, "`1` to `2`"),
        ] {
            assert!(all.contains(&want), "{want:?} in {all:?}");
        }
        assert!(all.iter().all(|(line, _)| ![5, 7, 8, 9, 20].contains(line)), "{all:?}");
        for m in &s.mistakes {
            let new = s.planted(m);
            assert!(new != SRC && new.lines().count() == SRC.lines().count(), "{m:?}");
        }
    }

    #[test]
    fn spacing_hides_nothing() {
        for (tight, wide) in [
            ("if a>=b{a}else{b}", "if a >= b { a } else { b }"), ("a<b&&b<a", "a < b && b < a"), ("a+b*2-1", "a + b * 2 - 1"), ("x+=1;y-=a", "x += 1\n y -= a"), ("a<<2|b>>1", "a << 2 | b >> 1"),
            ("for i in 0..a{g(i)}", "for i in 0 .. a { g(i) }"), ("if a\n >=\n b{a}else{b}", "if a >= b { a } else { b }"), ("a==1||!c", "a == 1 || !c"), ("f(a<b,b>a)", "f(a < b, b > a)"),
        ] {
            let bare = |code: &str| -> Vec<String> { plants(code).iter().map(|p| p.split_whitespace().collect()).collect() };
            assert_eq!(bare(tight), bare(wide), "{tight}");
            assert!(!plants(tight).is_empty(), "{tight}");
        }
    }

    #[test]
    fn every_way_of_writing_is_planted() {
        for (code, want) in [
            ("let x = !c", "`!` left out before `c`"), ("let x = -a", "`-` left out before `a`"), ("x /= 2", "`/=` to `*=`"), ("return 0xFFu64", "`0xFFu64` to `0x100u64`"), ("return 0xFFu64", "`0xFFu64` to `0xFEu64`"), ("if a + 1 > b { c }", "`1` to `0`"), ("let x = 1.5e3", "`1.5e3` to `0.5e3`"),
            ("let y = xs.all { x => x > 10 }", "`all` to `any`"), ("let y = xs.any(p)", "`any` to `all`"), ("let y = a.round()", "`round` to `round_ties_even`"), ("let y = from - 1", "`-` to `+`"), ("return in - 1", "`-` to `+`"), ("for i in -3..a { g(i) }", "`-` left out before `3`"), ("let x = 1.5e3", "`1.5e3` to `2.5e3`"),
            ("if c == '0' { a }", "`'0'` to `'1'`"), ("if done { return a }", "`return a` left out"), ("for i in 0..=a { g(i) }", "`..=` to `..`"), ("min(a, max(b, 3))", "`max` to `min`"),
            ("min(a, max(b, 3))", "`min(a, max(b, 3))`: the two arguments exchanged"), ("x = pair.0", "`0` to `1`"), ("let v = a ?? g(b)", "`?? g(b)` stops"), ("match a { 1 => return 2, _ => {} }", "`return 2` left out"),
            ("while c { g(a) }", "`c` to its opposite"), ("let s = r\"\\\"\n let y = a < b", "`<` to `<=`"), ("let s = r#\"a\"b\"#\n let y = a < b", "`<` to `<=`"), ("let s = \"${a+1}\"", "`+` to `-`"),
            ("let s = \"it's\" let c = 'q' let y = a>b", "`>` to `>=`"), ("let x = a ^ b & 3", "`&` to `|`"), ("list.push(a)", "`list.push(a)` left out"), ("let x = { q => q > 1 }", "`>` to `>=`"),
        ] {
            assert!(plants(code).iter().any(|p| p == want), "{code}: {:?}", plants(code));
        }
        for code in ["let v: Vec<Option<u8>> = Vec.new()", "let c = std.json.decode<Config>(text)", "let m: Map<str, f64>= Map.new()", "let n: Result<u8, std.Bad> = try g()"] {
            assert!(!plants(code).iter().any(|p| p.contains('<') && !p.contains("left out") || p.starts_with("`>")), "{code}: {:?}", plants(code));
        }
    }

    #[test]
    fn the_important_ones_come_first_and_silence_is_named() {
        let s = source("fn f(a: u64) -> u64 { if a > 1 { g(a + 1, 2) } else { h(\"x\") } }\nfn k(a: u64) -> u64 { a }\nimpl T {\n fn m(a: u64) -> u64 { a }\n}\n");
        let all: Vec<&Mistake> = s.mistakes.iter().collect();
        let few = Source::choose(&all, 3);
        assert!(few.len() == 3 && few[0].rank == 0 && few.iter().all(|m| m.rank <= 1), "{few:?}");
        assert_eq!(Source::choose(&all, 100).len(), all.len());
        // A long table must not push out the one comparison.
        let table = source(&format!("const T: [u64; 300] = [{}]\nfn f(a: u64) -> u64 {{ if a < 3 {{ return 0 }}\n T[a] }}\n", "7, ".repeat(300)));
        let all: Vec<&Mistake> = table.mistakes.iter().collect();
        assert!(all.len() > 500 && Source::choose(&all, 100).iter().any(|m| m.what == "`<` to `<=`"));
        assert_eq!(s.silent(), ["src/a.blood:2", "src/a.blood:4"]);
    }
}
