//! The codes of errors, as `E0308`, and the lines at the end that count what was told.
//!
//! rustc gives nearly every error of the same text the same code, so the text decides. It is looked for in `codes.txt`,
//! which `tools/codes.py` makes from rustc's tests. Where a text has several codes, the place that finds the error says
//! which: `Diagnostic::code`.
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock};

/// A line for each: the code, and the text with `*` for what is between backquotes and `0` for a number.
const TABLE: &str = include_str!("codes.txt");

/// The code of an error that begins with `text`.
#[cold]
pub fn of(text: &str) -> Option<&'static str> {
    let first = text.lines().next().unwrap_or("");
    if ["evaluation panicked", "entering unreachable code"]
        .iter()
        .any(|text| first.starts_with(text))
    {
        return Some("E0080");
    }
    let wanted = pattern(first);
    static CODES: ByText = ByText::new();
    CODES
        .get(&wanted, TABLE, |line| line.split_once(' ').map(|(code, text)| (text, code)))
        .first()
        .copied()
}

/// The lines of a table by the text that they are for. The tables have more than a thousand lines each, which is too
/// much to go through for each of thousands of warnings.
pub struct ByText(OnceLock<HashMap<&'static str, Vec<&'static str>>>);

impl ByText {
    pub const fn new() -> ByText {
        ByText(OnceLock::new())
    }

    /// What `table` says for `text`, in its order. `split` makes a line into its text and what is said for that.
    pub fn get(
        &self,
        text: &str,
        table: &'static str,
        split: fn(&'static str) -> Option<(&'static str, &'static str)>,
    ) -> &[&'static str] {
        let map = self.0.get_or_init(|| {
            let mut map: HashMap<_, Vec<_>> = HashMap::new();
            for (text, said) in table.lines().filter_map(split) {
                map.entry(text).or_default().push(said);
            }
            map
        });
        map.get(text).map_or(&[], |said| said)
    }
}

/// `text` as it is in the table.
pub fn pattern(text: &str) -> String {
    let mut out = String::new();
    let (mut quoted, mut number) = (false, false);
    // A backquote without a partner is as it is.
    let last = text.rfind('`').filter(|_| text.matches('`').count() % 2 == 1);
    for (i, c) in text.char_indices() {
        if c == '`' && last != Some(i) {
            out.push_str(if quoted { "`" } else { "`*" });
            (quoted, number) = (!quoted, false);
        } else if quoted {
            continue;
        } else if !c.is_ascii_digit() {
            out.push(c);
            number = false;
        } else if !number {
            out.push('0');
            number = true;
        }
    }
    out
}

/// What has been told so far.
struct Told {
    errors: usize,
    warnings: usize,
    codes: BTreeSet<String>,
}
static TOLD: Mutex<Told> = Mutex::new(Told { errors: 0, warnings: 0, codes: BTreeSet::new() });

/// Another build begins, whose errors are counted from nothing.
pub fn forget() {
    *TOLD.lock().unwrap() = Told { errors: 0, warnings: 0, codes: BTreeSet::new() };
}
/// Counts an error, with its code, or a warning.
#[cold]
pub fn count(level: &str, code: Option<&str>) {
    let mut told = TOLD.lock().unwrap();
    if level == "error" {
        told.errors += 1;
        told.codes.extend(code.map(String::from));
    } else {
        told.warnings += 1;
    }
}

/// The last lines: how many errors and warnings there were, and how to learn more about the codes. Each with its level.
#[cold]
pub fn summary() -> Vec<(&'static str, String)> {
    summary_of(&TOLD.lock().unwrap())
}
/// The same if one error with this code were all.
#[cold]
pub fn summary_of_one(code: Option<&str>) -> Vec<(&'static str, String)> {
    summary_of(&Told { errors: 1, warnings: 0, codes: code.map(String::from).into_iter().collect() })
}
fn summary_of(told: &Told) -> Vec<(&'static str, String)> {
    let many = |n: usize| if n == 1 { "" } else { "s" };
    let warnings = format!("{} warning{} emitted", told.warnings, many(told.warnings));
    if told.errors == 0 {
        return if told.warnings == 0 {
            vec![]
        } else {
            vec![("warning", warnings)]
        };
    }
    let errors = if told.errors == 1 {
        "aborting due to 1 previous error".into()
    } else {
        format!("aborting due to {} previous errors", told.errors)
    };
    let mut lines = vec![(
        "error",
        if told.warnings == 0 {
            errors
        } else {
            format!("{errors}; {warnings}")
        },
    )];
    let codes: Vec<&str> = told.codes.iter().map(|c| c.as_str()).collect();
    match codes[..] {
        [] => {}
        [one] => lines.push(("", format!("For more information about this error, try `rustc --explain {one}`."))),
        // As many as rustc names.
        [first, ..] => {
            let named = codes[..codes.len().min(9)].join(", ");
            let more = if codes.len() > 9 { "..." } else { "." };
            lines.push(("", format!("Some errors have detailed explanations: {named}{more}")));
            lines.push(("", format!("For more information about an error, try `rustc --explain {first}`.")));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_text_gives_the_code() {
        assert_eq!(of("mismatched types"), Some("E0308"));
        assert_eq!(of("cannot find value `a` in this scope"), Some("E0425"));
        assert_eq!(of("this function takes 12 arguments but 3 arguments were supplied"), Some("E0061"));
        assert_eq!(of("expected one of `a`, `b`, found `c`"), None);
    }
    #[test]
    fn a_backquote_without_a_partner_stays() {
        assert_eq!(pattern("unknown start of token: `"), "unknown start of token: `");
        assert_eq!(pattern("`a` and 10 of `"), "`*` and 0 of `");
    }
}
