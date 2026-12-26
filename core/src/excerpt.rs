//! Draws the lines of the source that an error is about, with what is wrong underlined:
//!
//! ```text
//!   --> src/main.rs:14:18
//!    |
//! 14 |     let a: u32 = b;
//!    |            ---   ^ expected `u32`, found `&str`
//!    |            |
//!    |            expected due to this
//! ```
//!
//! The layout is that of the crate `annotate-snippets` (MIT or Apache-2.0), with which rustc draws: which labels stand
//! beside their marks and which below them, how lines join a mark that begins on one line and ends on another, what is
//! cut out of long lines. Only its form without colours is here.
//!
//! Lines are counted from 1. Columns are counted from 0, as wide as the characters are shown.

use crate::change::Change;
use crate::fail::Applicability;

/// A stretch of the source that a message points at, and what is said there.
#[derive(Clone, Debug)]
pub struct Mark {
    pub start: usize,
    pub end: usize,
    /// Is this where the error is? Else it is a place that has to do with it.
    pub primary: bool,
    pub label: String,
    /// Is only the line shown, without a mark?
    pub unmarked: bool,
    /// Does it only say where a macro was called? In JSON `expansion` does that.
    pub of_call: bool,
    /// Where the macro was called that wrote this, for JSON.
    pub expansion: Option<Box<Expansion>>,
}

/// The call of a macro that has a mark in its definition. Each of these places has one mark.
#[derive(Clone, Debug)]
pub struct Expansion {
    pub call: Section,
    /// `name!`
    pub name: String,
    pub definition: Section,
}

/// Some lines of a file, and marks in them.
#[derive(Clone, Debug)]
pub struct Section {
    pub path: String,
    /// The number of the first one.
    pub line: usize,
    /// Where the text begins in the file.
    pub start: usize,
    pub text: String,
    /// Their offsets are those in `text`.
    pub marks: Vec<Mark>,
}

/// An error, or what is said to explain it: `note: the lint level is defined here`.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub level: &'static str,
    pub text: String,
    /// The file with the primary mark is the first.
    pub sections: Vec<Section>,
    /// What is proposed: the ways, of which one is enough.
    pub changes: Vec<Change>,
    pub applicability: Applicability,
    /// Is this said only once, however many errors it belongs to?
    pub once: bool,
}

/// How much of a line is shown, with the margin. rustc asks the terminal, and takes this if there is none.
const WIDTH: usize = 140;
/// Of a mark over several lines this many are shown at its beginning.
const SHOWN_LINES: usize = 4;

/// Of the ways to mend something this many are shown.
const SHOWN_WAYS: usize = 4;

/// All that is told below the first line of `parts[0]`, with a newline before it.
pub fn below(parts: &[Part]) -> String {
    let of_sections = parts.iter().flat_map(|part| &part.sections).map(digits);
    let of_changes = parts
        .iter()
        .flat_map(|part| &part.changes)
        .map(|change| change.last_line().to_string().len());
    let digits = of_sections.chain(of_changes).max().unwrap_or(0);
    let path = parts
        .first()
        .and_then(|part| part.sections.first())
        .map_or("", |section| &section.path);
    let margin = " ".repeat(digits);
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if i > 0 && part.sections.is_empty() && part.changes.is_empty() {
            out += &headed(&format!("{margin} = {}: ", part.level), &part.text);
            continue;
        }
        if i > 0 {
            let like: String = part.changes.iter().take(SHOWN_WAYS).map(Change::likeness).collect();
            out += &headed(&format!("{}: ", part.level), &format!("{}{like}", part.text));
        }
        for (j, section) in part.sections.iter().enumerate() {
            out += "\n";
            let is_last = j + 1 == part.sections.len() && (i > 0 || parts.len() == 1);
            out += &section.drawn(digits, j == 0, is_last);
        }
        for (j, change) in part.changes.iter().take(SHOWN_WAYS).enumerate() {
            out += "\n";
            out += &change.drawn(digits, path, j > 0).join("\n");
        }
        if part.changes.len() > SHOWN_WAYS {
            let more = part.changes.len() - SHOWN_WAYS;
            let plural = if more == 1 { "" } else { "s" };
            out += &format!("\n{margin} = and {more} other candidate{plural}");
        }
        // The lines of the error itself are set apart from what follows, those of a note are not.
        if i == 0 && parts.len() > 1 {
            out += &format!("\n{margin} |");
        }
    }
    out
}

/// `text` behind `head`, and its further lines below where it begins.
pub fn headed(head: &str, text: &str) -> String {
    let behind = format!("\n{}", " ".repeat(head.len()));
    head.to_string() + &shown(text).replace('\n', &behind)
}

/// How wide the margin must be.
fn digits(section: &Section) -> usize {
    let last = section
        .marks
        .iter()
        .map(|mark| mark.end)
        .max()
        .unwrap_or(0)
        .min(section.text.len());
    let newlines = section.text.as_bytes()[..last].iter().filter(|c| **c == b'\n').count();
    (section.line + newlines).to_string().len()
}

impl Section {
    /// `first`: is this the file with the error itself? Else it follows that. `last`: does nothing follow that begins
    /// with a line of its own?
    fn drawn(&self, digits: usize, first: bool, last: bool) -> String {
        let source = Source::new(self);
        let (depth, lines) = source.lines_with(&self.marks);
        let mut page = Page { digits, code: digits + 3 + if depth == 0 { 0 } else { depth + 1 }, rows: vec![] };
        let arrow = if first { "-->" } else { ":::" };
        let (line, column) = source.place_told(&self.marks, first);
        if !first {
            page.separator(0);
        }
        let row = page.rows.len();
        page.write(row, digits, &format!("{arrow} {}:{line}:{}", self.path, column + 1));
        page.separator(row + 1);
        page.lines(&source, &lines);
        let is_unmarked = |line: &Line| line.notes.iter().all(|note| note.piece == Piece::Between);
        if last && lines.last().is_some_and(is_unmarked) {
            page.separator(page.rows.len());
        }
        let rows: Vec<String> = page.rows.iter().map(|row| row.iter().collect()).collect();
        rows.join("\n")
    }
}

/// What of a mark is on one line.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    Whole,
    /// The first line of a mark over several lines. With its depth: which of the lines at the left, from 1, joins it
    /// to its end.
    Start(usize),
    End(usize),
    /// Nothing but that line.
    Between,
}

#[derive(Clone, Debug)]
struct Note<'a> {
    start: usize,
    end: usize,
    primary: bool,
    label: &'a str,
    piece: Piece,
}

impl Note<'_> {
    /// Does it take part of a row for itself, for the line to the left?
    fn takes_space(&self) -> bool {
        matches!(self.piece, Piece::Start(_) | Piece::End(_))
    }
    fn overlaps(&self, other: &Note, padding: usize) -> bool {
        (other.start..other.end).contains(&self.start) || (self.start..self.end + padding).contains(&other.start)
    }
    fn sign(&self) -> char {
        if self.primary {
            '^'
        } else {
            '-'
        }
    }
}

struct Line<'a> {
    number: usize,
    notes: Vec<Note<'a>>,
}

/// The lines around the marks.
struct Source<'a> {
    /// Number of the first one.
    first: usize,
    /// With the offset where each begins.
    lines: Vec<(usize, &'a str)>,
}

/// Where a mark begins or ends.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    line: usize,
    column: usize,
}

/// A mark over several lines.
struct Tall<'a> {
    mark: &'a Mark,
    start: Spot,
    end: Spot,
    primary: bool,
    depth: usize,
    /// Is there one that begins and ends where it does? Then it is drawn by that.
    twin: bool,
}

impl<'a> Source<'a> {
    fn new(section: &'a Section) -> Source<'a> {
        let mut lines = vec![];
        let mut at = 0;
        for line in section.text.split_inclusive('\n') {
            let shown = line.strip_suffix('\n').unwrap_or(line);
            lines.push((at, shown.strip_suffix('\r').unwrap_or(shown)));
            at += line.len();
        }
        if lines.is_empty() {
            lines.push((0, ""));
        }
        Source { first: section.line, lines }
    }
    fn line(&self, number: usize) -> &'a str {
        number
            .checked_sub(self.first)
            .and_then(|i| self.lines.get(i))
            .map_or("", |line| line.1)
    }
    /// The number of the line with offset `at`, the text before it there, and whether it is behind all text of the
    /// line.
    fn find(&self, at: usize) -> (usize, &'a str, bool) {
        let i = self.lines.partition_point(|line| line.0 <= at).max(1) - 1;
        let (start, text) = self.lines[i];
        let mut within = at.saturating_sub(start).min(text.len());
        while !text.is_char_boundary(within) {
            within -= 1;
        }
        (self.first + i, &text[..within], at > start + text.len())
    }
    fn spot(&self, at: usize) -> Spot {
        let (line, before, _) = self.find(at);
        Spot { line, column: width(before) }
    }
    /// Line and column to be told, that in characters.
    fn place_told(&self, marks: &[Mark], first: bool) -> (usize, usize) {
        let place = |mark: &Mark| {
            let (line, before, behind) = self.find(mark.start);
            (line, before.chars().count() + behind as usize)
        };
        let told = if first {
            marks.iter().filter(|mark| mark.primary).map(place).min()
        } else {
            None
        };
        told.or_else(|| marks.iter().map(place).min()).unwrap_or((1, 0))
    }

    /// The lines that are shown, with the marks on them, and how many lines join parts of marks at the left.
    fn lines_with<'m>(&self, marks: &'m [Mark]) -> (usize, Vec<Line<'m>>) {
        let mut shown: Vec<Line> = vec![];
        let mut add = |number: usize, note: Note<'m>| {
            let i = shown.partition_point(|line| line.number < number);
            if shown.get(i).map_or(true, |line| line.number != number) {
                shown.insert(i, Line { number, notes: vec![] });
            }
            shown[i].notes.push(note);
        };
        let mut tall = vec![];
        let mut in_order: Vec<&Mark> = marks.iter().collect();
        in_order.sort_by_key(|mark| self.find(mark.start).0);
        for mark in in_order {
            if mark.unmarked {
                let number = self.find(mark.start).0;
                add(number, Note { start: 0, end: 0, primary: false, label: "", piece: Piece::Between });
                continue;
            }
            let (start, mut end) = (self.spot(mark.start), self.spot(mark.end));
            if start.line != end.line {
                // The end of a line is a column of its own.
                end.column += self.find(mark.end).2 as usize;
                tall.push(Tall { mark, start, end, primary: mark.primary, depth: 1, twin: false });
                continue;
            }
            if start.column == end.column {
                end.column += 1;
            }
            let (start_line, start, end) = (start.line, start.column, end.column);
            add(start_line, Note { start, end, primary: mark.primary, label: &mark.label, piece: Piece::Whole });
        }
        let depth = set_depths(&mut tall);
        for mark in &tall {
            let label = &mark.mark.label[..];
            let at_end = |piece| Note {
                start: mark.end.column.saturating_sub(1),
                end: mark.end.column,
                primary: mark.primary,
                label,
                piece,
            };
            if mark.twin {
                add(mark.end.line, at_end(Piece::Whole));
                continue;
            }
            let (start, end) = (mark.start.column, mark.start.column + 1);
            let piece = Piece::Start(mark.depth);
            add(mark.start.line, Note { start, end, primary: mark.primary, label: "", piece });
            for number in self.lines_between(mark) {
                add(number, Note { start: 0, end: 0, primary: mark.primary, label: "", piece: Piece::Between });
            }
            add(mark.end.line, at_end(Piece::End(mark.depth)));
        }
        (depth, shown)
    }

    /// Which lines within a mark are shown: a few from the beginning, without those that say little at the end of
    /// these, and the last one if it says something.
    fn lines_between(&self, mark: &Tall) -> Vec<usize> {
        let says_something = |number: &usize| {
            let text = self.line(*number).trim();
            let remark = text.starts_with("//") && !text.starts_with("///") && !text.starts_with("//!");
            !remark && !["", "{", "}", "(", ")", "[", "]"].contains(&text)
        };
        let (first, last) = (mark.start.line, mark.end.line);
        let middle = (first + SHOWN_LINES).min(last);
        let until = (first..middle).rev().find(says_something).map_or(first, |number| number + 1);
        let mut lines: Vec<usize> = (first + 1..until).collect();
        if middle < last - 1 && says_something(&(last - 1)) {
            lines.push(last - 1);
        }
        lines
    }
}

/// Gives each of the marks over several lines its place at the left, so that none crosses another. How many are there?
fn set_depths(marks: &mut [Tall]) -> usize {
    marks.sort_by_key(|mark| (mark.start.line, usize::MAX - mark.end.line));
    let mut primary: Vec<(Spot, Spot)> = vec![];
    for i in 0..marks.len() {
        let (start, end) = (marks[i].start, marks[i].end);
        if marks[i].primary {
            primary.push((start, end));
        }
        for (j, other) in marks.iter_mut().enumerate() {
            let same = (other.start, other.end) == (start, end);
            let meet = other.start.line <= end.line && start.line <= other.end.line;
            if !same && meet {
                other.depth += 1;
            } else if same && i != j {
                other.twin = true;
            } else {
                other.primary |= primary.contains(&(other.start, other.end));
                break;
            }
        }
    }
    let deepest = marks.iter().map(|mark| mark.depth).max().unwrap_or(0);
    for mark in marks {
        mark.depth = deepest - mark.depth + 1;
    }
    deepest
}

/// Rows of characters, which are written in any order.
struct Page {
    digits: usize,
    /// The column where the code begins.
    code: usize,
    rows: Vec<Vec<char>>,
}

impl Page {
    fn put(&mut self, row: usize, column: usize, sign: char) {
        if row >= self.rows.len() {
            self.rows.resize(row + 1, vec![]);
        }
        let row = &mut self.rows[row];
        if column >= row.len() {
            row.resize(column + 1, ' ');
        }
        row[column] = sign;
    }
    fn write(&mut self, row: usize, column: usize, text: &str) {
        for (i, sign) in text.chars().enumerate() {
            self.put(row, column + i, sign);
        }
    }
    /// The line between the numbers and the code.
    fn separator(&mut self, row: usize) {
        self.put(row, self.digits + 1, '|');
    }
    /// The line at the left of a mark of this depth.
    fn joining(&mut self, row: usize, depth: usize) {
        self.put(row, self.digits + 2 + depth, '|');
    }
    /// Three points instead of what is in these columns.
    fn cut(&mut self, row: usize, from: usize, to: usize) {
        if let Some(row) = self.rows.get_mut(row).filter(|row| from < to && to <= row.len()) {
            row.splice(from..to, "...".chars());
        }
    }

    fn lines(&mut self, source: &Source, lines: &[Line]) {
        let window = Window::new(source, lines, WIDTH - self.code);
        // The depths of the marks that have begun and not ended.
        let mut open: Vec<usize> = vec![];
        for (i, line) in lines.iter().enumerate() {
            let before = self.rows.len();
            let turns = self.line(source.line(line.number), line, &window);
            let (ended, begun): (Vec<usize>, Vec<usize>) = turns.iter().partition(|depth| open.contains(depth));
            open.retain(|depth| !ended.contains(depth));
            for row in before..self.rows.len() {
                open.iter().for_each(|depth| self.joining(row, *depth));
            }
            open.extend(begun);
            // One line that is left out is shown instead of points.
            let left_out = lines.get(i + 1).map_or(0, |next| next.number - line.number - 1);
            let row = self.rows.len();
            match left_out {
                0 => continue,
                1 => {
                    self.code_line(source.line(line.number + 1), line.number + 1, &window);
                }
                _ => self.write(row, 0, "..."),
            }
            open.iter().for_each(|depth| self.joining(row, *depth));
        }
    }

    /// A line of the source in a new row, and how many columns of it are cut off at the left.
    fn code_line(&mut self, text: &str, number: usize, window: &Window) -> usize {
        let row = self.rows.len();
        let text = shown(text);
        let whole = width(&text);
        let left = window.left.min(whole);
        let right = if whole.saturating_sub(window.left) <= window.width {
            whole
        } else {
            whole.min(window.right)
        };
        let mut skipped = 0;
        let mut taken = 0;
        let code: Vec<char> = text
            .chars()
            .skip_while(|c| {
                let skip = skipped < left;
                skipped += if skip { char_width(*c) } else { 0 };
                skip
            })
            .take_while(|c| {
                taken += char_width(*c);
                taken <= right - left
            })
            .collect();
        for (i, c) in code.iter().enumerate() {
            self.put(row, self.code + i, *c);
        }
        if window.left > 0 {
            self.write(row, self.code, "...");
        }
        if whole > right {
            self.write(row, self.code + code.len().saturating_sub(3), "...");
        }
        self.write(row, 0, &format!("{number:>width$}", width = self.digits));
        self.separator(row);
        skipped.max(left)
    }

    /// A line with its marks. The depths of those over several lines that begin or end here.
    fn line(&mut self, text: &str, line: &Line, window: &Window) -> Vec<usize> {
        let row = self.rows.len();
        let left = self.code_line(text, line.number, window);
        let blank_before = |column: usize| shown(text).chars().take(column).all(char::is_whitespace);
        // Marks that begin with the text of the line need no row of their own.
        let begins = |note: &Note| match note.piece {
            Piece::Start(_) => blank_before(note.start),
            Piece::Between => true,
            _ => false,
        };
        let starts = |note: &Note| match note.piece {
            Piece::Start(depth) => Some(depth),
            _ => None,
        };
        if line.notes.iter().all(begins) {
            let depths: Vec<usize> = line.notes.iter().filter_map(starts).collect();
            for depth in &depths {
                self.put(row, self.digits + 2 + depth, '/');
            }
            return depths;
        }
        if line.notes.iter().all(|note| note.piece == Piece::Between) {
            return vec![];
        }
        // The rightmost first: its label may stand beside it, the others are below.
        let mut notes: Vec<Note> = line.notes.clone();
        notes.sort_by_key(|note| std::cmp::Reverse(note.start));
        let (mut placed, rows) = rows_of_labels(&notes);
        (row + 1..=row + rows + 1).for_each(|row| self.separator(row));
        self.lines_to_labels(row, rows, left, &placed);
        for (at, note) in &placed {
            let column = |column: usize| self.code + column.saturating_sub(left);
            if *at == 0 {
                let behind = if note.end == 0 { 2 } else { note.end + 1 };
                self.write(row + 1, column(behind), note.label);
            } else {
                self.write(row + at + 2, column(note.start), note.label);
            }
        }
        // Small marks over large ones.
        placed.sort_by_key(|(_, note)| (std::cmp::Reverse(note.end - note.start), note.primary));
        for (_, note) in &placed {
            for column in note.start..note.end {
                self.put(row + 1, (self.code + column).saturating_sub(left), note.sign());
            }
        }
        self.cut_long_marks(row, left, &notes, &placed);
        let turns = |(_, note): &(usize, &Note)| match note.piece {
            Piece::Start(depth) | Piece::End(depth) => Some(depth),
            _ => None,
        };
        placed.iter().filter_map(turns).collect()
    }

    /// The lines from marks down to their labels, and to the left where they join those of other lines.
    fn lines_to_labels(&mut self, row: usize, rows: usize, left: usize, placed: &[(usize, &Note)]) {
        for (at, note) in placed {
            if let Piece::Start(depth) | Piece::End(depth) = note.piece {
                let to = (self.code + note.start).saturating_sub(left);
                (self.digits + 3 + depth..to).for_each(|column| self.put(row + at + 1, column, '_'));
            }
        }
        for (at, note) in placed {
            let last = row + at + 1;
            if *at > 0 && (!note.label.is_empty() || note.takes_space()) {
                let column = (self.code + note.start).saturating_sub(left);
                (row + 1..=last).for_each(|row| self.put(row, column, '|'));
            }
            match note.piece {
                Piece::Start(depth) => {
                    self.put(last, self.digits + 2 + depth, ' ');
                    (last + 1..row + rows + 2).for_each(|row| self.joining(row, depth));
                }
                Piece::End(depth) => (row..=last).for_each(|row| self.joining(row, depth)),
                _ => {}
            }
        }
    }

    /// The middle of a mark that is much too long is left out.
    fn cut_long_marks(&mut self, row: usize, left: usize, notes: &[Note], placed: &[(usize, &Note)]) {
        let window = WIDTH - self.code;
        let crossed = |i: usize| {
            let crosses = |a: usize, b: usize| b > 1 && notes[b].overlaps(&notes[a], 0);
            (0..notes.len()).any(|j| crosses(i, j) || crosses(j, i))
        };
        for (i, (_, note)) in placed.iter().enumerate() {
            if crossed(i) || note.piece != Piece::Whole || note.end - note.start <= window * 2 {
                continue;
            }
            let pad = window / 3;
            let from = self.code + (note.start + pad).saturating_sub(left);
            let to = self.code + (note.end - pad).saturating_sub(left);
            self.cut(row, from, to);
            self.cut(row + 1, from, to);
        }
    }
}

/// How many rows below the marks each label is, 0 for one beside its mark, and how many rows that takes. `notes`: the
/// rightmost first.
fn rows_of_labels<'a, 'b>(notes: &'a [Note<'b>]) -> (Vec<(usize, &'a Note<'b>)>, usize) {
    let mut placed = vec![];
    let (mut rows, mut at) = (0usize, 0usize);
    for (i, note) in notes.iter().enumerate() {
        let labelled = !note.label.is_empty();
        let later = &notes[i + 1..];
        // Not beside the mark if that goes on below another one.
        let same_place = |other: &Note| (other.start, other.end) == (note.start, note.end) && other.label.is_empty();
        if at == 0 && labelled && later.iter().any(|other| other.overlaps(note, 0) && !same_place(other)) {
            at += 1;
        }
        placed.push((at, note));
        let pushes_down = |other: &Note| {
            let labels = !other.label.is_empty();
            let room = if labels { other.label.len() + 2 } else { 0 };
            let meet = other.overlaps(note, room);
            meet && labelled && labels
                || note.takes_space() && (labels || other.takes_space())
                || labelled && other.takes_space()
                || meet && other.end <= note.end && labels && at == 0
        };
        if later.iter().any(pushes_down) {
            at += 1;
        }
        rows = rows.max(at);
    }
    if rows != 0 {
        rows += 1;
    }
    // Where all begin here, they are turned round, so that their lines do not cross.
    if placed.iter().all(|(_, note)| matches!(note.piece, Piece::Start(_))) {
        let last = placed.iter().map(|(at, _)| *at).max().unwrap_or(0);
        placed.iter_mut().for_each(|(at, _)| *at = last - *at);
        rows = rows.saturating_sub(1);
    }
    (placed, rows)
}

/// Which columns of lines are shown that are too long, or begin with much space.
struct Window {
    left: usize,
    right: usize,
    width: usize,
}

impl Window {
    fn new(source: &Source, lines: &[Line], width_shown: usize) -> Window {
        // Room for points, and how much space at the beginning is too much, or left.
        const POINTS: usize = 6;
        const MUCH: usize = 20;
        const KEPT: usize = 4;
        let texts = || lines.iter().map(|line| source.line(line.number));
        let notes = || {
            let notes = lines.iter().flat_map(|line| &line.notes);
            notes.filter(|note| note.piece != Piece::Between)
        };
        let space = |text: &str| width(&text[..text.len() - text.trim_start().len()]);
        let space = texts().filter(|text| !text.trim().is_empty()).map(space).min().unwrap_or(0);
        let first = notes().map(|note| note.start).min().unwrap_or(0);
        let last = notes().map(|note| note.end).max().unwrap_or(0) + POINTS;
        let with_label = |note: &Note| {
            note.end
                + if note.label.is_empty() {
                    0
                } else {
                    width(note.label) + 1
                }
        };
        let last_label = notes().map(with_label).max().unwrap_or(0) + POINTS;
        let longest = texts().map(width).max().unwrap_or(0);

        let space = space.min(first).saturating_sub(POINTS);
        let first = first.saturating_sub(POINTS);
        let mut left = if space > MUCH { space - (MUCH - KEPT) } else { 0 };
        let mut right = longest.max(left);
        if right - left > width_shown {
            if last_label >= space && last_label - space <= width_shown {
                left = space;
                right = left + width_shown;
            } else if last_label - first <= width_shown {
                left = first.saturating_sub((width_shown - (last_label - first)) / 2);
                right = left + width_shown;
            } else if last - first <= width_shown {
                left = first.saturating_sub((width_shown - (last - first)) / 5 * 2);
                right = left + width_shown;
            } else {
                (left, right) = (first, last);
            }
        }
        Window { left, right, width: width_shown }
    }
}

/// `text` with characters that can be seen instead of those that control a terminal.
pub fn shown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => out.push_str("    "),
            '\0'..='\x1f' if c != '\n' => out.push(char::from_u32(0x2400 + c as u32).unwrap_or(c)),
            '\x7f' => out.push('␡'),
            '\u{200d}' => {}
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => out.push('�'),
            _ => out.push(c),
        }
    }
    out
}

pub fn width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// How many columns `c` takes.
fn char_width(c: char) -> usize {
    match c as u32 {
        9 => 4,
        0..=0x2ff => 1,
        0x300..=0x36f | 0x200b..=0x200f | 0x2060..=0x2064 | 0xfe00..=0xfe0f | 0xfeff => 0,
        0x1100..=0x115f
        | 0x2e80..=0x303e
        | 0x3041..=0x33ff
        | 0x3400..=0x4dbf
        | 0x4e00..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f680..=0x1f6ff
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}
