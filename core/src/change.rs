//! Draws a change of the source that a `help:` proposes:
//!
//! ```text
//!    |
//! 14 |     let a: &str = &b;
//!    |                   +
//! ```
//!
//! As excerpt.rs, this follows the crate `annotate-snippets` (MIT or Apache-2.0). There are four forms. What is only
//! added within a line has `+` below it, and `~` if it takes the place of something that it holds itself. If something
//! goes away, the lines are shown as they were, behind a `-`, and as they will be, behind a `+`. A new line stands
//! behind a `+`. Where the result has several lines, each has a sign of its own.
use crate::excerpt::{shown, width};

/// New text for a stretch of the source.
#[derive(Clone, Debug)]
pub struct Patch {
    /// Offsets in `Change::text`.
    pub start: usize,
    pub end: usize,
    pub with: String,
}

/// Lines of a file, and what is new in them.
#[derive(Clone, Debug)]
pub struct Change {
    pub path: String,
    /// The number of the first one, in which the first patch begins. The last one is that where the last patch ends.
    pub line: usize,
    pub text: String,
    /// Where the text begins in the file.
    pub start: usize,
    /// The patches as they were proposed, before they are made fit to be drawn.
    pub given: Vec<Patch>,
    /// One behind the other.
    pub patches: Vec<Patch>,
    /// Is an attribute added above the first line? Then that is shown too.
    pub is_attribute: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Form {
    Added,
    Exchanged,
    NewLine,
    Several,
}

/// How a change is drawn, worked out.
struct Drawing {
    form: Form,
    /// What is really new: patches without what they have in common with what was there.
    patches: Vec<Patch>,
    /// The lines as they will be, and which of them are new as a whole, in part, or not at all.
    result: Vec<(String, Newness)>,
    /// Where in the first of them each patch stands.
    columns: Vec<usize>,
}

#[derive(PartialEq, Clone, Copy)]
enum Newness {
    Whole,
    Part,
    None,
}

impl Change {
    /// What is said of a proposal that looks much like what is there.
    pub fn likeness(&self) -> &'static str {
        const DIGITS: [(char, char); 5] = [('0', 'O'), ('1', 'l'), ('5', 'S'), ('8', 'B'), ('9', 'g')];
        let (mut is_case, mut is_digit) = (false, false);
        for patch in &self.given {
            let old = &self.text[patch.start..patch.end];
            if old.len() != patch.with.len() || old == patch.with {
                continue;
            }
            let (mut other_case, mut digit, mut other) = (false, false, false);
            for (a, b) in old.chars().zip(patch.with.chars()).filter(|(a, b)| a != b) {
                // Of these the small letter looks like the capital one.
                let like_capital = a.eq_ignore_ascii_case(&b) && "cfikosuvwxyz".contains([a, b]);
                let like_digit = DIGITS.contains(&(a, b)) || DIGITS.contains(&(b, a));
                other_case |= like_capital;
                digit |= like_digit;
                other |= !like_capital && !like_digit;
            }
            is_case |= other_case && !other;
            is_digit |= digit && !other;
        }
        match (is_case, is_digit) {
            (true, true) => " (notice the capitalization and digit/letter confusion)",
            (true, false) => " (notice the capitalization)",
            (false, true) => " (notice the digit/letter confusion)",
            (false, false) => "",
        }
    }
    /// The last line number that is shown.
    pub fn last_line(&self) -> usize {
        let drawing = self.drawing();
        match drawing.form {
            Form::Added => self.line,
            Form::Exchanged => self.line_at(drawing.patches[0].end),
            Form::NewLine | Form::Several => self.line + drawing.result.len().saturating_sub(1),
        }
    }
    fn line_at(&self, at: usize) -> usize {
        self.line + self.text[..at].matches('\n').count()
    }
    /// The lines below `help: ..`. `path`: the file with the error, which is not named again. `follows`: is this
    /// another way, below the first one?
    pub fn drawn(&self, digits: usize, path: &str, follows: bool) -> Vec<String> {
        let drawing = self.drawing();
        let margin = " ".repeat(digits);
        let mut out = vec![];
        if !follows {
            if self.path != path {
                let start = drawing.patches[0].start;
                let line = self.text[..start].rfind('\n').map_or(0, |at| at + 1);
                let column = self.text[line..start].chars().count() + 1;
                out.push(format!("{margin}--> {}:{}:{column}", self.path, self.line_at(start)));
            }
            out.push(format!("{margin} |"));
        }
        let numbered = |number: usize, sign: char, text: &str| {
            let line = format!("{number:>digits$} {sign} {}", shown(text));
            line.trim_end().to_string()
        };
        match drawing.form {
            Form::Added => {
                out.push(numbered(self.line, '|', &drawing.result[0].0));
                out.push(format!("{margin} | {}", drawing.signs(&self.text)));
                return out;
            }
            Form::NewLine => out.push(numbered(self.line, '+', &drawing.result[0].0)),
            Form::Exchanged => {
                let result = drawing.result.first().map_or("", |line| &line.0);
                let mut lines: Vec<&str> = self.text.lines().collect();
                let is_kept = lines.last() == Some(&result);
                if is_kept {
                    lines.pop();
                }
                for (i, line) in lines.iter().enumerate() {
                    out.push(numbered(self.line + i, '-', line));
                }
                if !is_kept && !result.trim().is_empty() {
                    out.push(numbered(self.line, '+', result));
                }
            }
            Form::Several => {
                for (i, (line, newness)) in drawing.result.iter().enumerate() {
                    let sign = match newness {
                        Newness::Whole => '+',
                        Newness::Part => '~',
                        Newness::None => '|',
                    };
                    out.push(numbered(self.line + i, sign, line));
                }
            }
        }
        out.push(format!("{margin} |"));
        out
    }
    fn drawing(&self) -> Drawing {
        let patches: Vec<Patch> = self.patches.iter().map(|patch| patch.without_common(&self.text)).collect();
        let (mut whole, mut columns, mut new) = (String::new(), vec![], vec![]);
        let mut from = 0;
        for patch in &patches {
            whole += &self.text[from..patch.start];
            columns.push(whole.len());
            whole += &patch.with;
            new.push(columns[columns.len() - 1]..whole.len());
            from = patch.end;
        }
        if self.is_attribute || !whole.ends_with('\n') {
            whole += &self.text[from..];
        }
        let whole = whole.trim_end_matches('\n');
        let mut start = 0;
        let mut result = vec![];
        for line in whole.lines() {
            let end = start + line.len();
            // What is new in it, which may be nothing, at its beginning or end.
            let mut stretches = new.iter().filter(|new| new.start <= end && start <= new.end);
            let newness = match (stretches.next(), stretches.next()) {
                (None, _) => Newness::None,
                (Some(only), None) if only.start <= start && end <= only.end => Newness::Whole,
                (Some(only), None) if only.end == start => Newness::None,
                _ => Newness::Part,
            };
            result.push((line.to_string(), newness));
            start = end + 1;
        }
        let is_one_line = result.len() <= 1;
        let is_all = |patch: &Patch| patch.with.trim() == whole.trim();
        let form = if is_one_line && patches.iter().any(|patch| patch.loses(&self.text)) {
            Form::Exchanged
        } else if matches!(&patches[..], [one] if one.with.ends_with('\n') && is_all(one)) {
            Form::NewLine
        } else if is_one_line && !matches!(&patches[..], [one] if is_all(one)) {
            Form::Added
        } else {
            Form::Several
        };
        Drawing { form, patches, result, columns }
    }
}

impl Drawing {
    /// What stands below the only line: what is new in it.
    fn signs(&self, text: &str) -> String {
        let line = &self.result[0].0;
        let mut signs = String::new();
        for (patch, column) in self.patches.iter().zip(&self.columns) {
            let is_space = patch.with.trim().is_empty();
            let new = if is_space { &patch.with[..] } else { patch.with.trim() };
            let before = if is_space {
                0
            } else {
                patch.with.len() - patch.with.trim_start().len()
            };
            let start = width(&line[..*column]) + before;
            signs += &" ".repeat(start.saturating_sub(signs.len()));
            let sign = if !patch.loses(text) { "+" } else { "~" };
            signs += &sign.repeat(width(new));
        }
        signs
    }
}

impl Patch {
    /// `b` for `a` instead of `ab` for `aa`, if nothing of what was there goes away.
    fn without_common(&self, text: &str) -> Patch {
        let old = &text[self.start..self.end];
        if self.with.is_empty() {
            return self.clone();
        }
        let common = old.chars().zip(self.with.chars()).take_while(|(a, b)| a == b);
        let mut before: usize = common.map(|(a, _)| a.len_utf8()).sum();
        if !self.with.starts_with(old) && self.with.ends_with(old) {
            before = 0;
        }
        match self.with[before..].strip_suffix(&old[before..]) {
            Some(new) => Patch { start: self.start + before, end: self.start + before, with: new.into() },
            None => self.clone(),
        }
    }
    /// Is something no longer there?
    fn loses(&self, text: &str) -> bool {
        let old = text[self.start..self.end].trim();
        if old.is_empty() {
            return false;
        }
        let new = Patch { start: 0, end: old.len(), with: self.with.trim().into() };
        let rest = new.without_common(old);
        rest.start != rest.end
    }
}
