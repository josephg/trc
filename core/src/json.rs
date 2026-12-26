//! What is told in JSON, as cargo and editors read it: `--error-format=json`. The fields are those of
//! `rustc_errors::json` (MIT or Apache-2.0).
use crate::change::Change;
use crate::excerpt::{Expansion, Part, Section};

/// `text` as a string of JSON.
pub fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\t' => out += "\\t",
            '\r' => out += "\\r",
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn optional(text: Option<&str>) -> String {
    text.map_or("null".into(), string)
}

fn list(of: impl Iterator<Item = String>) -> String {
    format!("[{}]", of.collect::<Vec<_>>().join(","))
}

/// One error, warning or note by itself. `code`: of an error or the name of a lint. The first of `parts` has the places
/// of the message, the others are what belongs to it. `rendered`: all of it as text.
pub fn message(level: &str, code: Option<&str>, message: &str, parts: &[Part], rendered: &str) -> String {
    let help = parts.first().and_then(help_in_label);
    let code = code.map_or("null".into(), |code| format!("{{\"code\":{},\"explanation\":null}}", string(code)));
    let spans = list(parts.first().into_iter().flat_map(spans));
    let children = list(parts.iter().skip(1).map(child).chain(help));
    format!(
        "{{\"$message_type\":\"diagnostic\",\"message\":{},\"code\":{code},\"level\":{},\"spans\":{spans},\
        \"children\":{children},\"rendered\":{}}}\n",
        string(message),
        string(level),
        string(rendered)
    )
}

/// A note or a help.
fn child(part: &Part) -> String {
    format!(
        "{{\"message\":{},\"code\":null,\"level\":{},\"spans\":{},\"children\":[],\"rendered\":null}}",
        string(&part.text),
        string(part.level),
        list(spans(part).into_iter())
    )
}

/// In text a short help stands beside the place, as `help: remove this semicolon` or `help: use the new name: `a``; in
/// JSON it is one as all others. What is said, and what is to stand there.
fn short_help(label: &str) -> Option<(&str, &str)> {
    let help = label.strip_prefix("help: ")?;
    if let Some((text, new)) = help.strip_suffix('`').and_then(|help| help.split_once(": `")) {
        return Some((text.split(NOTICE).next().unwrap_or(text), new));
    }
    (help.contains("remove") || help.contains("removing")).then_some((help, ""))
}

/// What is said behind a help whose name differs from the wrong one in the case of letters alone.
const NOTICE: &str = " (notice the ";

/// The help that the label of the error is, if it is one.
fn help_in_label(error: &Part) -> Option<String> {
    let section = error.sections.first()?;
    let mut marks = section.marks.iter().filter(|mark| mark.primary);
    let (mark, (text, new)) = marks.find_map(|mark| Some((mark, short_help(&mark.label)?)))?;
    let applicability = if new.is_empty() || text.starts_with("if this is intentional") {
        "MachineApplicable"
    } else {
        "MaybeIncorrect"
    };
    let span = Span { is_primary: true, change: Some((new, applicability)), ..Span::default() };
    let span = span.written(&Lines::of(section), mark.start, mark.end);
    Some(format!(
        "{{\"message\":{},\"code\":null,\"level\":\"help\",\"spans\":[{span}],\"children\":[],\"rendered\":null}}",
        string(text)
    ))
}

/// What is said of a mark. Of the place itself that may be nothing, of any other it is said with no words then.
fn label_of(mark: &crate::excerpt::Mark) -> Option<&str> {
    let is_none = mark.primary && (mark.label.is_empty() || short_help(&mark.label).is_some());
    (!is_none).then_some(&mark.label[..])
}

fn spans(part: &Part) -> Vec<String> {
    let of_section = |section: &Section| {
        // A place that has a label as well as a short help is there once.
        let is_double = |mark: &crate::excerpt::Mark| {
            let of_same = |other: &crate::excerpt::Mark| {
                (other.start, other.end) == (mark.start, mark.end) && other.primary && label_of(other).is_some()
            };
            mark.primary && label_of(mark).is_none() && section.marks.iter().any(of_same)
        };
        let marks = section
            .marks
            .iter()
            .filter(|mark| !mark.unmarked && !mark.of_call && !is_double(mark));
        // First what something is said of.
        let is_said = |mark: &&crate::excerpt::Mark| !mark.primary || label_of(mark).is_some();
        let (said, others): (Vec<_>, Vec<_>) = marks.partition(is_said);
        let of_mark = |mark: &crate::excerpt::Mark| {
            Span {
                is_primary: mark.primary,
                label: label_of(mark),
                expansion: mark.expansion.as_deref(),
                ..Span::default()
            }
            .written(&Lines::of(section), mark.start, mark.end)
        };
        said.into_iter().chain(others).map(of_mark).collect::<Vec<_>>()
    };
    let of_change = |change: &Change| {
        let of_patch = |patch: &crate::change::Patch| {
            Span {
                is_primary: true,
                change: Some((&patch.with, part.applicability.name())),
                ..Span::default()
            }
            .written(&Lines::changed_by(change), patch.start, patch.end)
        };
        change.given.iter().map(of_patch).collect::<Vec<_>>()
    };
    let changes = part.changes.iter().flat_map(of_change);
    part.sections.iter().flat_map(of_section).chain(changes).collect()
}

/// Some lines of a file.
struct Lines<'a> {
    path: &'a str,
    /// The number of the first one, and its offset in the file.
    line: usize,
    start: usize,
    text: &'a str,
}

impl<'a> Lines<'a> {
    fn of(section: &'a Section) -> Lines<'a> {
        Lines {
            path: &section.path,
            line: section.line,
            start: section.start,
            text: &section.text,
        }
    }
    fn changed_by(change: &'a Change) -> Lines<'a> {
        Lines { path: &change.path, line: change.line, start: change.start, text: &change.text }
    }
    /// The number of the line in which offset `at` of the text is, where that line begins, and the column of `at`,
    /// counted in characters from 1.
    fn place(&self, at: usize) -> (usize, usize, usize) {
        let before = &self.text[..at];
        let begin = before.rfind('\n').map_or(0, |newline| newline + 1);
        let line = self.line + before.matches('\n').count();
        (line, begin, before[begin..].chars().count() + 1)
    }
}

/// What is said of a stretch of the source beside where it is.
#[derive(Default)]
struct Span<'a> {
    is_primary: bool,
    label: Option<&'a str>,
    /// What is to stand there, and how sure that is.
    change: Option<(&'a str, &'a str)>,
    expansion: Option<&'a Expansion>,
}

impl Span<'_> {
    /// `start..end` are offsets in the text of `lines`.
    fn written(&self, lines: &Lines, start: usize, end: usize) -> String {
        // A place of no length behind the last newline belongs to the line before.
        let is_end = start == end && end == lines.text.len() && lines.text.ends_with('\n');
        let place = |at: usize| match lines.place(at - is_end as usize) {
            (line, begin, column) => (line, begin, column + is_end as usize),
        };
        let ((first, begin, from), (last, last_begin, to)) = (place(start), place(end));
        let mut shown = vec![];
        let mut at = begin;
        for (i, line) in lines.text[begin..].split('\n').take(last - first + 1).enumerate() {
            let from = if i == 0 { from } else { 1 };
            let to = if at == last_begin { to } else { line.chars().count() + 1 };
            let text = string(line.trim_end_matches('\r'));
            shown.push(format!("{{\"text\":{text},\"highlight_start\":{from},\"highlight_end\":{to}}}"));
            at += line.len() + 1;
        }
        // The first place of all is that of what stands nowhere, and has no text.
        if lines.start + end == 0 {
            shown.clear();
        }
        let expansion = self.expansion.map_or("null".into(), expansion);
        format!(
            "{{\"file_name\":{},\"byte_start\":{},\"byte_end\":{},\"line_start\":{first},\"line_end\":{last},\
            \"column_start\":{from},\"column_end\":{to},\"is_primary\":{},\"text\":[{}],\"label\":{},\
            \"suggested_replacement\":{},\"suggestion_applicability\":{},\"expansion\":{expansion}}}",
            string(lines.path),
            lines.start + start,
            lines.start + end,
            self.is_primary,
            shown.join(","),
            optional(self.label),
            optional(self.change.map(|change| change.0)),
            optional(self.change.map(|change| change.1)),
        )
    }
}

fn expansion(of: &Expansion) -> String {
    let span = |section: &Section| {
        let mark = &section.marks[0];
        let outer = mark.expansion.as_deref();
        Span { expansion: outer, ..Span::default() }.written(&Lines::of(section), mark.start, mark.end)
    };
    format!(
        "{{\"span\":{},\"macro_decl_name\":{},\"def_site_span\":{}}}",
        span(&of.call),
        string(&of.name),
        span(&of.definition)
    )
}
