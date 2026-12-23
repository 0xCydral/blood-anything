//! Short advice for the compiler's codes and traps. The advice is read from `docs/llm/errors.md`, so the
//! documentation and the tool can never say different things.

const ERRORS: &str = include_str!("../docs/llm/errors.md");

/// The last cell of the table row whose first cell is exactly `` `code` ``.
pub fn fix(code: &str) -> Option<String> {
    let first = format!("`{code}`");
    ERRORS.lines().find_map(|line| {
        // `\|` is a bar inside a cell.
        let row = line.trim().strip_prefix('|')?.strip_suffix('|')?.replace("\\|", "\u{1}");
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        (cells.len() > 1 && cells[0] == first).then(|| cells[cells.len() - 1].replace('\u{1}', "|"))
    })
}

/// The first code in the text that the table knows, and `file:line` if the text names one.
pub fn read(text: &str) -> (Option<String>, Option<String>) {
    let words = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let code = words.filter(|w| w.contains('_')).find(|w| fix(w).is_some()).map(String::from);
    let place = text.split_whitespace().find_map(|w| {
        let at = w.find("src/")?;
        // The compiler sees the port in a workspace; the file is the user's own.
        let before = &w[..at];
        let path = if before.ends_with("port/") {
            format!("port/{}", &w[at..])
        } else if before.ends_with("rules/") {
            w[at + 4..].to_string()
        } else if before.ends_with("bridge/") || before.ends_with("program/") {
            return None;
        } else {
            w[at..].to_string()
        };
        let mut parts = path.split(':');
        let (file, line) = (parts.next()?, parts.next()?);
        let line: String = line.chars().take_while(char::is_ascii_digit).collect();
        (file.ends_with(".blood") && !line.is_empty()).then(|| format!("{file}:{line}"))
    });
    (code, place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_and_places_are_found() {
        assert!(fix("integer_overflow").is_some_and(|f| f.contains("wrapping_")));
        assert_eq!(fix("no_such_code"), None);
        assert_eq!(fix("Code"), None);
        let trap = "trap: division_by_zero in port:port.fee at port/src/port.blood:5; more";
        assert_eq!(read(trap), (Some("division_by_zero".into()), Some("port/src/port.blood:5".into())));
        let refusal = "[check] rejected type_mismatch: u64 and f64 (port.fee)\n  --> port/src/port.blood:12:9";
        assert_eq!(read(refusal), (Some("type_mismatch".into()), Some("port/src/port.blood:12".into())));
        let own = "trap: bounds_check in area:area.area at area/src/area.blood:7: index 3";
        assert_eq!(read(own).1, Some("src/area.blood:7".into()));
        assert_eq!(read("no `len` on f64 at rules/src/rules.blood:4:2").1, Some("rules.blood:4".into()));
        assert_eq!(read("trap: bounds_check in probe:probe.index (expr 0)").1, None);
    }
}
