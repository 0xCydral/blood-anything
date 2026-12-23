//! Finds recursion in the compiled port. It reads the LLVM IR the compiler wrote, so generics, closures and
//! renamed helpers are all seen as what they became, which a search through the source would miss.

use std::collections::{HashMap, HashSet};

/// Every function defined in the IR, with every symbol its body mentions. A function whose address is only
/// taken counts as called: a closure is passed that way.
fn graph(ir: &str) -> HashMap<&str, HashSet<&str>> {
    let mut out: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut current = None;
    for line in ir.lines() {
        if line.starts_with("define ") {
            current = symbols(line).next();
            if let Some(name) = current {
                out.entry(name).or_default();
            }
        } else if line == "}" {
            current = None;
        } else if let Some(name) = current {
            out.entry(name).or_default().extend(symbols(line));
        }
    }
    out
}

fn symbols(line: &str) -> impl Iterator<Item = &str> {
    line.split('@').skip(1).filter_map(|rest| match rest.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next(),
        None => rest.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '$' | '.' | '_' | '-'))).next(),
    }).filter(|s| !s.is_empty())
}

/// `blood$port_port.fee$3c28..` is `port.fee` in package `port`.
fn port_name<'a>(symbol: &'a str, package: &str) -> Option<&'a str> {
    symbol.strip_prefix("blood$")?.strip_prefix(package)?.strip_prefix('_')?.split('$').next()
}

/// One circle of calls for each port function that can reach itself, as `port.a -> port.b -> port.a`.
/// `None` when the IR holds no function of the port at all, so that nothing was checked.
pub fn recursion(ir: &str, package: &str) -> Option<Vec<String>> {
    let g = graph(ir);
    let mut ports: Vec<&str> = g.keys().copied().filter(|s| port_name(s, package).is_some()).collect();
    if ports.is_empty() {
        return None;
    }
    ports.sort_unstable();
    let mut found = Vec::new();
    let mut in_circle: HashSet<&str> = HashSet::new();
    for start in ports {
        if in_circle.contains(start) {
            continue;
        }
        // Breadth first, so the circle shown is a shortest one.
        let mut from: HashMap<&str, &str> = HashMap::new();
        let mut queue = std::collections::VecDeque::from([start]);
        'search: while let Some(at) = queue.pop_front() {
            let mut next: Vec<&str> = g.get(at).into_iter().flatten().copied().collect();
            next.sort_unstable();
            for to in next {
                if to == start {
                    let mut path = vec![start, at];
                    while let Some(before) = from.get(path[path.len() - 1]) {
                        path.push(before);
                    }
                    path.reverse();
                    path.dedup();
                    if path.len() == 1 {
                        path.push(start);
                    }
                    in_circle.extend(&path);
                    let names: Vec<&str> = path.iter().map(|s| port_name(s, package).unwrap_or(s)).collect();
                    found.push(names.join(" -> "));
                    break 'search;
                }
                if g.contains_key(to) && !from.contains_key(to) {
                    from.insert(to, at);
                    queue.push_back(to);
                }
            }
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::recursion;

    #[test]
    fn circles_are_found_and_plain_calls_are_not() {
        let ir = "\
define i64 @blood$port_port.a$1(i64 %x) {
  %r = call fastcc i64 @blood$port_port.b$2(i64 %x)
}
define i64 @blood$port_port.b$2(i64 %x) {
  %r = call fastcc i64 @blood$std_std.min$3(i64 %x)
}
define i64 @blood$std_std.min$3(i64 %x) {
  ret i64 %x
}
";
        assert_eq!(recursion(ir, "port"), Some(vec![]));
        let direct = ir.replace("ret i64 %x", "%r = call i64 @blood$std_std.min$3(i64 %x)");
        assert_eq!(recursion(&direct, "port"), Some(vec![]), "recursion inside the library is not the port's");
        let own = ir.replace("@blood$std_std.min$3(i64 %x)\n}", "@blood$port_port.b$2(i64 %x)\n}");
        assert_eq!(recursion(&own, "port"), Some(vec!["port.b -> port.b".to_string()]));
        // Through the library, and only by address, as a closure is.
        let through = ir.replace("ret i64 %x", "store ptr @\"blood$port_port.a$1\", ptr %slot");
        assert_eq!(recursion(&through, "port"), Some(vec!["port.a -> port.b -> blood$std_std.min$3 -> port.a".to_string()]));
        assert_eq!(recursion("define void @main() {\n}\n", "port"), None);
    }
}
