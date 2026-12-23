//! Reads Blood source just well enough to change one small thing in it, and to mark which blocks are entered.
//! It does not have to understand everything: a change the compiler refuses is counted as refused.

use std::collections::BTreeMap;

/// Printed by the marker of block 0; block 7 prints 7 more.
const MARK: usize = 900_000_000;

/// A block of statements: the body of a function, a branch or a loop.
#[derive(Debug, Clone)]
pub struct Block {
    pub file: String,
    pub line: usize,
    /// The line of source that opens it.
    pub text: String,
    /// The block around it, as an index into the same list.
    pub outer: Option<usize>,
    /// Just behind its `{`.
    at: usize,
}

/// One planted mistake.
#[derive(Debug, Clone)]
pub struct Mistake {
    pub file: String,
    pub line: usize,
    /// "`<` to `<=`"
    pub what: String,
    pub block: Option<usize>,
    from: usize,
    to: usize,
    new: String,
}

pub struct Source {
    pub files: BTreeMap<String, String>,
    pub blocks: Vec<Block>,
    pub mistakes: Vec<Mistake>,
}

/// The source with the inside of strings and comments blanked out, byte for byte. Code inside `${..}` stays, without
/// its braces. Also the places of the closing quotes.
fn blank(src: &str) -> (Vec<u8>, Vec<usize>) {
    enum In {
        Code,
        Text,
        /// `${`, and how many `{` are open inside it.
        Hole(u32),
    }
    let b = src.as_bytes();
    let mut out = b.to_vec();
    let mut ends = Vec::new();
    let mut stack = vec![In::Code];
    let mut i = 0;
    while i < b.len() {
        match stack.last_mut() {
            Some(In::Text) => match b[i] {
                b'\\' => {
                    out[i] = b' ';
                    i += 1;
                    if i < b.len() && b[i] != b'\n' {
                        out[i] = b' ';
                    }
                }
                b'"' => {
                    ends.push(i);
                    stack.pop();
                }
                b'$' if b.get(i + 1) == Some(&b'{') => {
                    out[i] = b' ';
                    i += 1;
                    out[i] = b' ';
                    stack.push(In::Hole(0));
                }
                b'\n' => {}
                _ => out[i] = b' ',
            },
            top => match b[i] {
                b'"' => stack.push(In::Text),
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    while i < b.len() && b[i] != b'\n' {
                        out[i] = b' ';
                        i += 1;
                    }
                    continue;
                }
                b'\'' => {
                    // A character: 'x', '\n', '"'. Anything longer is not one.
                    let from = i + if b.get(i + 1) == Some(&b'\\') { 3 } else { 2 };
                    if let Some(n) = b.iter().skip(from).take(8).position(|c| *c == b'\'') {
                        out[i + 1..from + n].fill(b' ');
                        i = from + n;
                    }
                }
                b'{' => {
                    if let Some(In::Hole(n)) = top {
                        *n += 1;
                    }
                }
                b'}' => match top {
                    Some(In::Hole(0)) => {
                        out[i] = b' ';
                        stack.pop();
                    }
                    Some(In::Hole(n)) => *n -= 1,
                    _ => {}
                },
                _ => {}
            },
        }
        i += 1;
    }
    (out, ends)
}

const WORDS: [&str; 19] = [
    "fn", "if", "else", "while", "for", "loop", "try", "provide", "match", "catch", "struct", "enum", "trait", "impl", "needs", "fails", "test", "requires", "ensures",
];

/// The last keyword in front of a `{`, which decides what the braces hold.
fn keyword(header: &str) -> Option<&'static str> {
    let mut text = header.to_string();
    // The finished lists of a function's services and failures stand between `fn` and its body.
    for list in ["needs {", "fails {"] {
        if let Some(from) = text.find(list)
            && let Some(n) = text[from..].find('}')
        {
            text.replace_range(from..=from + n, " ");
        }
    }
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).rev().find_map(|w| WORDS.into_iter().find(|k| *k == w))
}

struct Open {
    /// Its index in the list, for a block of statements.
    block: Option<usize>,
    /// Inside a test, or outside every function: nothing is planted here.
    idle: bool,
    parens: i32,
    /// Where the header went on, for the lists behind `needs` and `fails`.
    header: Option<usize>,
}

fn line_of(src: &str, at: usize) -> usize {
    src.as_bytes()[..at].iter().filter(|b| **b == b'\n').count() + 1
}

impl Source {
    /// `files` are the package's sources without its test files.
    pub fn read(files: BTreeMap<String, String>) -> Source {
        let mut s = Source { files, blocks: vec![], mistakes: vec![] };
        for (file, src) in s.files.clone() {
            let (code, ends) = blank(&src);
            let owner = s.find_blocks(&file, &src, &code);
            s.find_mistakes(&file, &src, &code, &ends, &owner);
        }
        s
    }

    /// Fills `blocks` and says for every byte which block it is in; `None` where nothing may be planted.
    fn find_blocks(&mut self, file: &str, src: &str, code: &[u8]) -> Vec<Option<Option<usize>>> {
        let mut owner = vec![None; code.len()];
        let mut stack: Vec<Open> = Vec::new();
        let (mut header, mut parens, mut constant) = (0, 0, false);
        for i in 0..code.len() {
            let level = stack.last().map_or(0, |o| o.parens);
            match code[i] {
                b'(' | b'[' => parens += 1,
                b')' | b']' => parens -= 1,
                b'\n' | b';' if parens <= level => {
                    header = i + 1;
                    constant = false;
                }
                b'=' if stack.is_empty() && !constant => {
                    let words = String::from_utf8_lossy(&code[header..i]).into_owned();
                    constant = words.split_whitespace().any(|w| w == "const");
                }
                b'>' if i > 0 && code[i - 1] == b'=' => header = i + 1,
                b'{' => {
                    let text = String::from_utf8_lossy(&code[header.min(i)..i]).into_owned();
                    let word = keyword(&text);
                    let arrow = text.trim().is_empty() && String::from_utf8_lossy(&code[..i]).trim_end().ends_with("=>");
                    let statements = arrow || matches!(word, Some("fn" | "if" | "else" | "while" | "for" | "loop" | "try" | "provide"));
                    let outer = stack.last();
                    let idle = outer.map_or(!matches!(word, Some("fn" | "impl" | "trait")), |o| o.idle) || word == Some("test");
                    let around = stack.iter().rev().find_map(|o| o.block);
                    let block = (statements && !idle).then(|| {
                        let line = line_of(src, i);
                        let text = src.lines().nth(line - 1).unwrap_or_default().trim().to_string();
                        self.blocks.push(Block { file: file.into(), line, text, outer: around, at: i + 1 });
                        self.blocks.len() - 1
                    });
                    let back = matches!(word, Some("needs" | "fails")).then_some(header);
                    stack.push(Open { block, idle, parens, header: back });
                    header = i + 1;
                }
                b'}' => {
                    let Some(o) = stack.pop() else { continue };
                    parens = o.parens;
                    header = o.header.unwrap_or(i + 1);
                    if let Some(b) = o.block
                        && code[self.blocks[b].at..i].iter().all(u8::is_ascii_whitespace)
                    {
                        // Nothing in it that could be left out. It is always the newest one.
                        self.blocks.truncate(b);
                    }
                }
                _ => {}
            }
            let inside = stack.iter().rev().find_map(|o| o.block);
            if (inside.is_some() && stack.last().is_some_and(|o| !o.idle)) || constant {
                owner[i] = Some(inside);
            }
        }
        owner
    }

    fn find_mistakes(&mut self, file: &str, src: &str, code: &[u8], ends: &[usize], owner: &[Option<Option<usize>>]) {
        let mut found: Vec<(usize, usize, String, String)> = Vec::new();
        let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let at = |i: usize| code.get(i).copied().unwrap_or(b' ');
        // With their spaces: `<` and `>` also stand around types, and `-` in front of numbers.
        const SWAPS: [(&str, &str); 18] = [
            (" <= ", " < "), (" >= ", " > "), (" < ", " <= "), (" > ", " >= "), (" == ", " != "), (" != ", " == "), (" && ", " || "), (" || ", " && "), (" += ", " -= "),
            (" -= ", " += "), (" *= ", " += "), (" + ", " - "), (" - ", " + "), (" * ", " + "), (" / ", " * "), (" % ", " / "), (" << ", " >> "), (" >> ", " << "),
        ];
        for (a, b) in SWAPS {
            for i in 0..code.len().saturating_sub(a.len() - 1) {
                if code[i..].starts_with(a.as_bytes()) {
                    found.push((i, i + a.len(), b.into(), format!("`{}` to `{}`", a.trim(), b.trim())));
                }
            }
        }
        for (a, b) in [("true", "false"), ("false", "true")] {
            for i in 0..code.len() {
                if code[i..].starts_with(a.as_bytes()) && !is_word(at(i + a.len())) && (i == 0 || !is_word(at(i - 1))) {
                    found.push((i, i + a.len(), b.into(), format!("`{a}` to `{b}`")));
                }
            }
        }
        let mut i = 0;
        while i < code.len() {
            if !code[i].is_ascii_digit() || (i > 0 && (is_word(at(i - 1)) || (at(i - 1) == b'.' && (i < 2 || at(i - 2) != b'.')))) {
                i += 1;
                continue;
            }
            let start = i;
            while at(i).is_ascii_digit() || at(i) == b'_' {
                i += 1;
            }
            let whole = i;
            if at(i) == b'.' && at(i + 1).is_ascii_digit() {
                i += 1;
                while at(i).is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = String::from_utf8_lossy(&code[start..i]).replace('_', "");
            let new = if i == whole { text.parse::<u128>().ok().map(|n| (n + 1).to_string()) } else { text.parse::<f64>().ok().map(|x| format!("{:?}", x + 1.0)) };
            // 0x1F and 1e9 are left alone; 8u32 is not.
            if let Some(new) = new.filter(|_| !matches!(at(i), b'x' | b'b' | b'o' | b'e' | b'E')) {
                found.push((start, i, new.clone(), format!("`{text}` to `{new}`")));
            }
        }
        for end in ends {
            let start = src[..*end].rfind('"').unwrap_or(0);
            let text: String = src[start + 1..*end].chars().take(20).collect();
            found.push((*end, *end, "~".into(), format!("a `~` added to \"{text}\"")));
        }
        let mut from = 0;
        for line in src.split_inclusive('\n') {
            let blanked = String::from_utf8_lossy(&code[from..from + line.len()]).into_owned();
            let text = blanked.trim();
            let indent = blanked.len() - blanked.trim_start().len();
            let span = (from + indent, from + indent + text.len());
            let shown: String = src[span.0..span.1].chars().take(50).collect();
            let balanced = [('(', ')'), ('[', ']'), ('{', '}')].iter().all(|(a, b)| text.matches(*a).count() == text.matches(*b).count());
            let first = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or_default();
            let assigns = [" = ", " += ", " -= ", " *= ", " /= ", " ^= ", " |= ", " &= "].iter().any(|op| text.contains(op));
            let calls = text.ends_with(')') || text.ends_with(")?");
            let own_line = !["let", "return", "if", "else", "while", "for", "match", "assert", "fn", "pub", "priv", "const", "namespace"].contains(&first) && !first.is_empty();
            if matches!(text, "continue" | "break") || (balanced && own_line && !text.contains("=>") && !text.ends_with(',') && (assigns || (calls && !text.starts_with('.')))) {
                found.push((span.0, span.1, String::new(), format!("`{shown}` left out")));
            }
            // A condition without a comparison has nothing else to change.
            if let Some(c) = text.split("if ").nth(1).and_then(|r| r.split_once(" {")).map(|(c, _)| c.trim())
                && !c.is_empty() && !["<", ">", "==", "!=", "&&", "||", " is ", "let ", "{"].iter().any(|w| c.contains(w))
                && let Some(k) = blanked.find(&format!("if {c} {{"))
            {
                let (a, b) = (from + k + 3, from + k + 3 + c.len());
                let c = &src[a..b];
                found.push((a, b, format!("!({c})"), format!("`{c}` to `!({c})`")));
            }
            from += line.len();
        }
        found.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        for (from, to, new, what) in found {
            if let Some(Some(block)) = owner.get(from) {
                let line = line_of(src, from + usize::from(src.as_bytes()[from] == b' '));
                self.mistakes.push(Mistake { file: file.into(), line, what, block: *block, from, to, new });
            }
        }
    }

    /// The file with this mistake in it.
    pub fn planted(&self, m: &Mistake) -> String {
        let src = &self.files[&m.file];
        format!("{}{}{}", &src[..m.from], m.new, &src[m.to..])
    }

    /// Every file with a marker at the start of the given blocks, on a line of its own.
    pub fn marked(&self, blocks: &[usize]) -> BTreeMap<String, String> {
        let mut out = self.files.clone();
        let mut order = blocks.to_vec();
        order.sort_by_key(|b| std::cmp::Reverse(self.blocks[*b].at));
        for b in order {
            let block = &self.blocks[b];
            if let Some(text) = out.get_mut(&block.file) {
                text.insert_str(block.at, &format!("\ndbg({}u64)\n", MARK + b));
            }
        }
        out
    }

    /// The marked block nearest above a line of a marked file.
    pub fn marker_above(&self, marked: &str, line: usize) -> Option<usize> {
        marked.lines().take(line).filter_map(|l| l.strip_prefix("dbg(")?.strip_suffix("u64)")?.parse::<usize>().ok()?.checked_sub(MARK)).last()
    }

    /// Which markers were printed.
    pub fn heard(&self, text: &str) -> Vec<usize> {
        let mut v: Vec<usize> = text.lines().filter_map(|l| l.rsplit(": ").next()?.trim().parse::<usize>().ok()?.checked_sub(MARK)).filter(|b| *b < self.blocks.len()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"namespace a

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
"#;

    fn source() -> Source {
        Source::read(BTreeMap::from([("src/a.blood".to_string(), SRC.to_string())]))
    }

    #[test]
    fn blocks_are_statements_only() {
        let s = source();
        let list: Vec<(usize, Option<usize>)> = s.blocks.iter().map(|b| (b.line, b.outer)).collect();
        assert_eq!(list, [(8, None), (10, Some(0)), (11, Some(0)), (13, Some(0)), (15, Some(0))]);
        let marked = &s.marked(&[0, 1, 4])["src/a.blood"];
        assert!(marked.contains("&& xs.len() == 0 {\ndbg(900000001u64)\n return"));
        let line = marked.lines().position(|l| l.contains("many")).unwrap() + 1;
        assert_eq!(s.marker_above(marked, line), Some(4));
        assert_eq!(s.heard("src/a.blood:9: 900000004\nx: 12\nsrc/a.blood:3: 900000001\nsrc/a.blood:3: 900000001\n"), [1, 4]);
    }

    #[test]
    fn mistakes_change_code_and_nothing_else() {
        let s = source();
        let all: Vec<(usize, &str)> = s.mistakes.iter().map(|m| (m.line, m.what.as_str())).collect();
        for want in [
            (3, "`5` to `6`"), (10, "`>` to `>=`"), (10, "`&&` to `||`"), (10, "`==` to `!=`"), (10, "`+` to `-`"), (10, "`1` to `2`"), (11, "`+=` to `-=`"),
            (12, "`7` to `8`"), (13, "`xs.is_empty()` to `!(xs.is_empty())`"), (15, "`1` to `2`"),
        ] {
            assert!(all.contains(&want), "{want:?} in {all:?}");
        }
        assert!(all.iter().all(|(line, _)| ![5, 7, 8, 9, 20].contains(line)), "{all:?}");
        for m in &s.mistakes {
            let new = s.planted(m);
            assert!(new != SRC && new.lines().count() == SRC.lines().count(), "{m:?}");
        }
    }
}
