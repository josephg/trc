//! What the compiler says, in the form that is asked for: for people, or as JSON for cargo.
use super::words::{Name, Words};
use crate::excerpt::Part;
use crate::{codes, json};
use std::sync::OnceLock;

/// Report as cargo wants it: `--error-format=json`; and what was written, for `--json=artifacts`.
pub static JSON: OnceLock<bool> = OnceLock::new();
pub fn error(msg: &str, at: &str) {
    tell("error", msg, at);
}
/// `level`: error or warning.
pub fn tell(level: &str, msg: &str, at: &str) {
    tell_with(level, codes::of(msg).filter(|_| level == "error"), msg, at, &[]);
}
/// Tells what was told, in numbers.
pub fn end_of_report() {
    for (level, text) in codes::summary() {
        eprint!("{}", last_line(level, &text));
    }
}
/// An error behind what was told in numbers.
pub fn last_error(text: &str) {
    eprint!("{}", last_line("error", text));
}
/// One of the last lines, in the form that is asked for.
fn last_line(level: &str, text: &str) -> String {
    let line = if level.is_empty() {
        format!("{text}\n")
    } else {
        format!("{level}: {text}\n\n")
    };
    if JSON.get().is_none() {
        return line;
    }
    json::message(if level.is_empty() { "failure-note" } else { level }, None, text, &[], &line)
}
/// `code`: `E0308`, if the error has one. `at`: what stands below the first line, which `parts` has in pieces.
pub fn tell_with(level: &str, code: Option<&str>, msg: &str, at: &str, parts: &[Part]) {
    codes::count(level, code);
    crate::limits::is_told(msg);
    eprint!("{}", rendered(level, code, msg, at, parts));
}
/// The text for that, in the form that is asked for.
fn rendered(level: &str, code: Option<&str>, msg: &str, at: &str, parts: &[Part]) -> String {
    let head = code.map_or(level.to_string(), |c| format!("{level}[{c}]"));
    let (text, lint) = without_lint(msg);
    let told = format!("{}{at}\n\n", crate::excerpt::headed(&format!("{head}: "), text));
    if JSON.get().is_none() {
        return told;
    }
    // Cargo looks for some lints, as for `unused_crate_dependencies`, whose crates it finds in the message, and tells
    // them in its own way.
    json::message(level, code.or(lint), text, parts, &told)
}
/// What a lint says has its name behind it, as `[dead_code]`: the message without that, and the name.
pub fn without_lint(msg: &str) -> (&str, Option<&str>) {
    let is_name = |n: &str| n.bytes().all(|c| c == b'_' || c.is_ascii_lowercase() || c.is_ascii_digit());
    match msg.strip_suffix(']').and_then(|m| m.rsplit_once(" [")).filter(|x| is_name(x.1)) {
        Some((text, name)) => (text, Some(name)),
        None => (msg, None),
    }
}
/// All that is written if this is the only error.
#[cold]
pub fn only_error(code: Option<&str>, msg: &str, at: &str, parts: &[Part]) -> String {
    let last: String = codes::summary_of_one(code)
        .iter()
        .map(|(level, text)| last_line(level, text))
        .collect();
    rendered("error", code, msg, at, parts) + &last
}
/// Are the crates of `--extern` that nothing names told by `unused`, and not as a lint: `--json=unused-externs`?
pub static EXTERNS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Cargo says itself which dependencies are not needed: it puts together what it hears of all crates of a package.
pub fn unused(level: &str, names: &[String]) {
    eprintln!(
        "{{\"$message_type\":\"unused_extern\",\"lint_level\":\"{level}\",\"unused_extern_names\":[{}]}}",
        names.iter().map(|n| json::string(n)).collect::<Vec<_>>().join(",")
    );
}
/// Tells that `file` is written.
pub fn wrote(file: &str, what: &str) {
    if JSON.get() == Some(&true) {
        eprintln!("{{\"$message_type\":\"artifact\",\"artifact\":{},\"emit\":\"{what}\"}}", json::string(file));
    }
}
/// The command line is wrong.
pub(super) fn bad(m: String) -> ! {
    eprintln!("error: {m}");
    std::process::exit(1)
}
/// Finds out how to tell things, from `--error-format` and `--json`.
pub(super) fn choose_form(words: &Words) {
    if !words.last(Name::ErrorFormat).is_some_and(|f| f.starts_with("json")) {
        return;
    }
    let asked = || words.all(Name::Json).flat_map(|x| x.split(','));
    let _ = JSON.set(asked().any(|x| x == "artifacts"));
    EXTERNS.store(asked().any(|x| x.starts_with("unused-externs")), std::sync::atomic::Ordering::Relaxed);
}
