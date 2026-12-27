//! Which placeholder of a text like that of `println` is for a value that cannot be formatted.
use crate::fail::{unless_wrong, Applicability, Edit, InText, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, str_bytes};
use crate::marks::Extent;

/// `{name:>5?}` in such a text.
#[derive(Default)]
struct Placeholder {
    /// From which character to which, with the braces.
    from: usize,
    to: usize,
    /// The number of the argument, or its name; and whether that is written.
    number: Option<usize>,
    name: String,
    is_written: bool,
    /// Index in `KINDS`.
    kind: usize,
    /// Where `.*` stands, which takes an argument of its own, and which.
    precision: Option<(usize, usize)>,
    /// `1$` as the width or the precision: from which character to which, and the number.
    counts: Vec<(usize, usize, usize)>,
    has_format: bool,
}

/// The placeholders of a text.
fn placeholders(text: &[char]) -> Vec<Placeholder> {
    let mut found = vec![];
    let (mut at, mut next) = (0, 0);
    while at < text.len() {
        if text[at] != '{' {
            at += 1;
            continue;
        }
        if text.get(at + 1) == Some(&'{') {
            at += 2;
            continue;
        }
        let Some(len) = text[at..].iter().position(|c| *c == '}') else {
            break;
        };
        let inner = &text[at + 1..at + len];
        let colon = inner.iter().position(|c| *c == ':').unwrap_or(inner.len());
        let name: String = inner[..colon].iter().collect();
        let format: String = inner[colon..].iter().collect();
        let format = format.trim_end();
        let mut this = Placeholder {
            from: at,
            to: at + len + 1,
            name: name.trim().into(),
            has_format: format.len() > 1,
            ..Placeholder::default()
        };
        if let Some(star) = format.find(".*") {
            let star = format[..star].chars().count();
            this.precision = Some((at + 1 + colon + star, next));
            next += 1;
        }
        this.number = this.name.parse().ok();
        this.is_written = !this.name.is_empty();
        if !this.is_written {
            this.number = Some(next);
            next += 1;
        }
        let digits = |end: usize| (0..end).rev().take_while(|i| inner[*i].is_ascii_digit()).last();
        for end in (colon..inner.len()).filter(|i| inner[*i] == '$') {
            if let Some(start) = digits(end) {
                let number: String = inner[start..end].iter().collect();
                this.counts
                    .extend(number.parse().map(|number| (at + 1 + start, at + 2 + end, number)));
            }
        }
        let kind = ["?", "x", "X", "o", "b", "e", "E", "p"]
            .iter()
            .position(|end| format.ends_with(end));
        this.kind = kind.map_or(0, |kind| kind + 1);
        found.push(this);
        at += len + 1;
    }
    found
}

/// The text of a macro like `println`, as one literal of the source.
struct Text<'g> {
    g: &'g G,
    /// The token, which is a string.
    token: u32,
    all: Vec<Placeholder>,
    value: Vec<char>,
}

impl Text<'_> {
    fn new(g: &G, token: u32) -> Option<Text<'_>> {
        if g.tok(token).kind() != k::STR || g.src.get(g.offset(token)).is_none_or(|c| !matches!(c, b'"' | b'r')) {
            return None;
        }
        let value = String::from_utf8_lossy(&str_bytes(g.lit(g.tok(token).payload()), 0)).to_string();
        let value: Vec<char> = value.chars().collect();
        Some(Text { g, token, all: placeholders(&value), value })
    }
    /// The characters `from..to` in the file.
    fn stretch(&self, from: usize, to: usize, primary: bool, label: &str) -> Option<InText> {
        let (_, start) = self.g.within_string(self.token, from)?;
        let (_, last) = self.g.within_string(self.token, to - 1)?;
        let bytes = self.value[to - 1].len_utf8();
        Some(InText { start, end: last + bytes, primary, label: label.into() })
    }
    /// An argument that begins at `q`.
    fn argument(&self, q: u32, primary: bool, label: &str) -> InText {
        let (start, end) = crate::marks::stretch(self.g, self.g.srcpos(q), Extent::Expr, "");
        InText { start, end, primary, label: label.into() }
    }
    /// An error that is told of these places, of which one at least is primary.
    fn error(&self, msg: String, places: Vec<InText>) -> Option<CompileError> {
        let first = places.iter().filter(|place| place.primary).map(|place| place.start).min()?;
        let file = self.g.cut(self.token)?.file;
        let mut e = CompileError { at: Some((file, first)), ..CompileError::new(self.token, msg) }.unlabelled();
        e.more.get_or_insert_default().in_text = places;
        Some(e)
    }
    /// The same with `more` behind the last placeholder.
    fn with_more(&self, more: &str) -> Remark {
        let (start, end) = crate::marks::stretch(self.g, self.token, Extent::Token, "");
        let mut text = String::from_utf8_lossy(&self.g.src[start..end]).to_string();
        text.insert_str(text.rfind('"').unwrap_or(text.len()), more);
        self.instead(text, "")
    }
    /// Proposes `text` for the literal.
    fn instead(&self, text: String, help: &str) -> Remark {
        Remark {
            level: "help",
            text: help.into(),
            ways: vec![vec![Edit { from: self.token, to: self.token + 1, is_behind: false, with: text }]],
            applicability: Applicability::MaybeIncorrect,
            ..Remark::default()
        }
    }
}

fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

/// The text at `tk` asks for more arguments than those that begin at `starts`.
#[cold]
pub fn too_few(g: &G, tk: u32, starts: &[u32]) -> Option<CompileError> {
    unless_wrong(|| too_few_in(&Text::new(g, g.srcpos(tk))?, starts)).flatten()
}

fn too_few_in(text: &Text, starts: &[u32]) -> Option<CompileError> {
    let given = starts.len();
    let there = match given {
        0 => "no arguments were given".to_string(),
        1 => "there is 1 argument".into(),
        n => format!("there are {n} arguments"),
    };
    let is_numbered = |x: &Placeholder| x.is_written && x.number.is_some() || !x.counts.is_empty();
    let mut places = vec![];
    let mut notes: Vec<&str> = vec![];
    let msg = if text.all.iter().any(is_numbered) {
        let mut missing: Vec<usize> = vec![];
        for x in &text.all {
            if let Some(number) = x.number.filter(|number| *number >= given) {
                missing.push(number);
                let (from, to) = if x.is_written {
                    (x.from + 1, x.from + 1 + x.name.chars().count())
                } else {
                    (x.from + 1, x.from + 2)
                };
                places.push(text.stretch(from, to, true, "")?);
            }
            for &(from, to, number) in x.counts.iter().filter(|x| x.2 >= given) {
                missing.push(number);
                places.push(text.stretch(from, to, true, "")?);
            }
        }
        missing.sort_unstable();
        missing.dedup();
        notes.push("positional arguments are zero-based");
        let texts: Vec<String> = missing.iter().map(|number| number.to_string()).collect();
        let list = match &texts[..] {
            [one] => one.clone(),
            [one, other] => format!("{one} and {other}"),
            [first @ .., last] => format!("{}, and {last}", first.join(", ")),
            [] => return None,
        };
        format!("invalid reference to positional argument{} {list} ({there})", plural(missing.len()))
    } else {
        let mut holes = 0;
        for x in text.all.iter().filter(|x| !x.is_written) {
            holes += 1 + x.precision.is_some() as usize;
            places.push(text.stretch(x.from, x.to, true, "")?);
        }
        for q in starts {
            places.push(text.argument(*q, false, ""));
        }
        for (star, number) in text.all.iter().filter_map(|x| x.precision) {
            let how = if holes == 1 {
                "is 1 argument".to_string()
            } else {
                format!("are {holes} arguments")
            };
            let label = format!(
                "this precision flag adds an extra required argument at position {number}, which is why there {how} \
                 expected"
            );
            places.push(text.stretch(star, star + 2, false, &label)?);
            notes = vec!["positional arguments are zero-based"];
        }
        format!("{holes} positional argument{} in format string, but {there}", plural(holes))
    };
    if text
        .all
        .iter()
        .any(|x| x.has_format && x.kind == 0 || x.precision.is_some() || !x.counts.is_empty())
    {
        notes.push("for information about formatting flags, visit https://doc.rust-lang.org/std/fmt/index.html");
    }
    let e = text.error(msg, places)?;
    Some(notes.into_iter().fold(e, |e, note| e.note(note)))
}

/// The error `msg` about the characters `from..to` of the text at `tk`.
#[cold]
pub fn at(g: &G, tk: u32, from: usize, to: usize, msg: String) -> CompileError {
    let place = |text: Text| text.error(msg.clone(), vec![text.stretch(from, to, true, "")?]);
    let e = unless_wrong(|| Text::new(g, g.srcpos(tk)).and_then(place)).flatten();
    let e = e.unwrap_or_else(|| CompileError::new(tk, msg));
    e.note(
        "the only appropriate formatting traits are:\n\
         - ``, which uses the `Display` trait\n\
         - `?`, which uses the `Debug` trait\n\
         - `e`, which uses the `LowerExp` trait\n\
         - `E`, which uses the `UpperExp` trait\n\
         - `o`, which uses the `Octal` trait\n\
         - `p`, which uses the `Pointer` trait\n\
         - `b`, which uses the `Binary` trait\n\
         - `x`, which uses the `LowerHex` trait\n\
         - `X`, which uses the `UpperHex` trait",
    )
}

/// The text ends at `end` within the placeholder that `open` begins.
#[cold]
pub fn not_closed(g: &G, tk: u32, open: usize, end: usize) -> CompileError {
    let msg = "invalid format string: expected `}` but string was terminated";
    let place = |text: Text| {
        let brace = text.stretch(open, open + 1, false, "because of this opening brace")?;
        let (_, start) = g.within_string(text.token, end)?;
        let label = "expected `}` in format string".into();
        text.error(msg.into(), vec![InText { start, end: start + 1, primary: true, label }, brace])
    };
    let found = unless_wrong(|| Text::new(g, g.srcpos(tk)).and_then(place)).flatten();
    found.unwrap_or_else(|| CompileError::new(tk, msg))
}

/// Fails if the placeholder at `open` is `{a.b}`, which is not possible.
#[cold]
pub fn of_field(g: &G, tk: u32, open: usize, starts: &[u32]) {
    let made = |text: Text| {
        let is_path = |c: &&char| c.is_alphanumeric() || matches!(c, '_' | '.');
        let len = text.value[open + 1..].iter().take_while(is_path).count();
        let path: String = text.value[open + 1..open + 1 + len].iter().collect();
        let (_, last) = path.rsplit_once('.')?;
        let what = match last.chars().next()? {
            c if c.is_ascii_digit() => "tuple index access",
            _ => "field access",
        };
        let place = text.stretch(open + 1, open + 1 + len, true, "not supported in format string")?;
        let (start, end) = crate::marks::stretch(g, text.token, Extent::Token, "");
        let number = starts.len();
        let source = |from: usize, to: usize| String::from_utf8_lossy(&g.src[from..to]).to_string();
        let changed = format!("{}{number}{}", source(start, place.start), source(place.end, end));
        let mut help = text.instead(changed, "consider using a positional formatting argument instead");
        let mut last_token = text.token;
        while !matches!(g.tok(last_token + 1).kind(), k::RP | k::RB | k::RC) {
            last_token = g.behind_tree(last_token + 1) - 1;
        }
        help.ways[0].push(Edit::behind(last_token, format!(", {path}")));
        help.applicability = Applicability::MachineApplicable;
        let e = text.error(format!("invalid format string: {what} isn't supported"), vec![place])?;
        let e = e.note("consider moving this expression to a local variable and then using the local here instead");
        Some(e.remark(help))
    };
    if let Some(Some(e)) = unless_wrong(|| Text::new(g, g.srcpos(tk)).and_then(made)) {
        e.raise();
    }
}

/// Fails if what stands at `tk`, where the text of a macro like `println` should be, is no text and no macro that may
/// give one. The arguments end at `end`.
#[cold]
pub fn no_text(g: &G, tk: u32, end: u32) {
    let is_call = (tk..end)
        .take_while(|q| matches!(g.tok(*q).kind(), k::IDENT | k::PATH | k::KW | k::MACID))
        .last()
        .is_some_and(|last| g.tok(last).kind() == k::MACID);
    if is_call {
        return;
    }
    let source = g.srcpos(tk);
    let count = crate::spans::list(g, tk, end).len();
    let text = vec!["{}"; count].join(" ");
    let way = vec![Edit { from: source, to: source, is_behind: false, with: format!("\"{text}\", ") }];
    CompileError::new(tk, "format argument must be a string literal")
        .marking(Extent::Expr)
        .unlabelled()
        .remark(Remark {
            level: "help",
            text: "you might be missing a string literal to format with".into(),
            ways: vec![way],
            applicability: Applicability::MaybeIncorrect,
            ..Remark::default()
        })
        .raise();
}

/// Where `name` stands as a placeholder of the text at `token`.
#[cold]
pub fn name_in_text(g: &G, token: u32, name: &str) -> Option<InText> {
    let find = || {
        let text = Text::new(g, token)?;
        let this = text.all.iter().find(|x| x.name == name)?;
        let space = text.value[this.from + 1..].iter().take_while(|c| c.is_whitespace()).count();
        let from = this.from + 1 + space;
        text.stretch(from, from + name.chars().count(), true, "")
    };
    unless_wrong(find).flatten()
}

/// `%d` and the like in a text, as placeholders. None if there is none that is known.
fn of_printf(literal: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = literal;
    let mut has_any = false;
    while let Some(at) = rest.find('%') {
        out += &rest[..at];
        let body = &rest[at + 1..];
        let digits = body.bytes().take_while(|c| c.is_ascii_digit() || *c == b'.').count();
        let (size, kind) = (&body[..digits], body[digits..].chars().next());
        let kind = match kind {
            Some('d' | 'i' | 'u' | 's' | 'c' | 'f' | 'F') => "",
            Some('x') => "x",
            Some('X') => "X",
            Some('o') => "o",
            Some('e') => "e",
            Some('E') => "E",
            Some('p') => "p",
            _ => {
                out.push('%');
                rest = body;
                continue;
            }
        };
        let size = match size.split_once('.') {
            _ if size.is_empty() => String::new(),
            Some(("", precision)) => format!(".{precision}"),
            Some((width, precision)) => format!(">{width}.{precision}"),
            None => format!(">{size}"),
        };
        has_any = true;
        out += &if size.is_empty() && kind.is_empty() {
            "{}".into()
        } else {
            format!("{{:{size}{kind}}}")
        };
        rest = &body[digits + 1..];
    }
    has_any.then_some(out + rest)
}

/// Some arguments of those that begin at `starts` are not used by the text at `tk`. `named`: which have a name.
#[cold]
pub fn unused(g: &G, tk: u32, starts: &[u32], used: &[bool], named: &[usize]) -> Option<CompileError> {
    unless_wrong(|| unused_in(&Text::new(g, g.srcpos(tk))?, starts, used, named)).flatten()
}

fn unused_in(text: &Text, starts: &[u32], used: &[bool], named: &[usize]) -> Option<CompileError> {
    let g = text.g;
    let idle: Vec<usize> = (0..used.len()).filter(|i| !used[*i]).collect();
    let label_of = |i: usize| {
        if named.contains(&i) {
            "named argument never used"
        } else {
            "argument never used"
        }
    };
    // `println!("{x}", x)`
    let name_of = |i: &usize| {
        let q = g.srcpos(starts[*i]);
        let is_name = g.tok(q).kind() == k::IDENT && matches!(g.tok(q + 1).kind(), k::COMMA | k::RP | k::RB | k::RC);
        is_name.then(|| g.name(g.tok(q).payload()))
    };
    let is_named_in = |i: &&usize| name_of(i).is_some_and(|name| text.all.iter().any(|x| x.name == name));
    let double: Vec<usize> = idle
        .iter()
        .filter(|i| !named.contains(i))
        .filter(is_named_in)
        .copied()
        .collect();
    if !double.is_empty() {
        let mut places: Vec<InText> = double.iter().map(|i| text.argument(starts[*i], true, "")).collect();
        let removable = named.is_empty();
        if let ([only], true) = (&mut places[..], removable) {
            only.label = "help: this can be removed".into();
        }
        let is_double = |x: &&Placeholder| double.iter().any(|i| name_of(i) == Some(&x.name));
        let of_name = |x: &Placeholder| text.stretch(x.from + 1, x.from + 1 + x.name.chars().count(), true, "");
        let names: Vec<InText> = text.all.iter().filter(is_double).filter_map(of_name).collect();
        let verb = if names.len() == 1 {
            "the formatting specifier is referencing the binding already"
        } else {
            "the formatting specifiers are referencing the bindings already"
        };
        let e = text.error(format!("redundant argument{}", plural(double.len())), places)?;
        return Some(e.remark(Remark {
            level: "note",
            text: verb.into(),
            in_text: names,
            all_primary: true,
            ..Remark::default()
        }));
    }
    let mut places: Vec<InText> = idle.iter().map(|i| text.argument(starts[*i], true, label_of(*i))).collect();
    let (start, end) = crate::marks::stretch(g, text.token, Extent::Token, "");
    let literal = String::from_utf8_lossy(&g.src[start..end]).to_string();
    let foreign = of_printf(&literal).filter(|_| idle.len() > starts.len() / 2);
    let msg = match &idle[..] {
        [one] => label_of(*one).to_string(),
        _ => "multiple unused formatting arguments".into(),
    };
    let of_text = match idle.len() {
        1 if foreign.is_none() => Some("formatting specifier missing"),
        1 => None,
        _ => Some("multiple missing formatting specifiers"),
    };
    if let Some(label) = of_text {
        places.push(InText { start, end, primary: false, label: label.into() });
    }
    let e = text.error(msg, places)?;
    let count = match idle.len() {
        1 => "a format specifier".to_string(),
        n => format!("{n} format specifiers"),
    };
    if let Some(better) = foreign {
        let e = e.note("printf formatting is not supported; see the documentation for `std::fmt`");
        let mut help = text.instead(better, "format specifiers use curly braces");
        help.applicability = Applicability::MachineApplicable;
        return Some(e.remark(help));
    }
    if used.contains(&true) {
        let e = if idle.len() > 1 {
            e.note(format!("consider adding {count}"))
        } else {
            e
        };
        return Some(e);
    }
    let mut help = text.with_more(&"{}".repeat(idle.len()));
    help.text = format!("format specifiers use curly braces, consider adding {count}");
    Some(e.remark(help))
}

/// The text that the argument at `q` of a macro is for, and which one it is.
fn text_for(g: &G, q: u32) -> Option<(u32, usize, Option<String>)> {
    let mut open = q - 1;
    while !crate::mac::opens(g.tok(open)) {
        open = match g.tok(open).kind() {
            k::RP | k::RB | k::RC | k::NTC => crate::attr::open_of(g, open) - 1,
            k::SEMI | k::EOF => return None,
            _ => open - 1,
        };
    }
    let is_macro = g.tok(open - 1) == k::BANG || g.tok(open - 1).kind() == k::MACID;
    if !is_macro {
        return None;
    }
    let starts = crate::spans::list(g, open + 1, open + g.tok(open).payload());
    let name = (g.tok(q - 1) == k::EQ).then(|| g.name(g.tok(q - 2).payload()).to_string());
    let start = if name.is_some() { q - 2 } else { q };
    let this = starts.iter().position(|x| *x == start)?;
    let is_text = |x: &u32| g.tok(*x).kind() == k::STR && matches!(g.tok(*x + 1), k::COMMA);
    let text = starts[..this].iter().position(is_text)?;
    Some((starts[text], this - text - 1, name))
}

/// `e`, which says that the value at `tok` does not implement trait `tr`, and the placeholder that asks for it.
#[cold]
pub fn explain(g: &G, tok: u32, tr: TraitId, mut e: CompileError) -> CompileError {
    let Some(kind) = crate::fx::fmtc::KINDS.iter().position(|lang| g.lang_tr(*lang) == tr) else {
        return e;
    };
    if tok == 0 || tok == NONE {
        return e;
    }
    let source = g.srcpos(tok);
    let is_inline = g.tok(source).kind() == k::STR && g.tok(tok).kind() == k::IDENT;
    let found = if is_inline {
        Some((source, usize::MAX, Some(g.name(g.tok(tok).payload()).to_string())))
    } else {
        unless_wrong(|| text_for(g, source)).flatten()
    };
    let Some((text, index, name)) = found else { return e };
    let Some(text) = Text::new(g, text) else { return e };
    let is_this = |x: &&Placeholder| {
        x.kind == kind
            && match x.number {
                Some(number) => number == index,
                None => Some(&x.name) == name.as_ref(),
            }
    };
    let Some(this) = text.all.iter().find(is_this) else {
        return e;
    };
    let label = if is_inline {
        ""
    } else {
        "required by this formatting parameter"
    };
    let Some(place) = text.stretch(this.from, this.to, is_inline, label) else {
        return e;
    };
    let more = e.more.as_mut().unwrap();
    if let Some(unmet) = &mut more.unmet {
        unmet.is_formatted = true;
    }
    if let (Some(cut), true) = (g.cut(text.token), is_inline) {
        e.at = Some((cut.file, place.start));
    }
    e.more.as_mut().unwrap().in_text.push(place);
    e
}
