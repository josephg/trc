//! For JSON: which macro wrote the text that a mark is on, and where it was called. As rustc does it, what a `for` or a
//! `?` stands for counts as written by a macro too. Only for errors, and only if they are told in JSON.
use crate::around::opener;
use crate::excerpt::Expansion;
use crate::fail::Labelled;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::report::{section, Marked, Stretch};

/// What is marked in the text of `place` comes from this expansion.
pub struct Made {
    place: Stretch,
    /// Only if all of it is marked?
    whole: bool,
    by: Expansion,
}

impl Made {
    pub fn has(&self, marked: &Stretch) -> bool {
        let place = &self.place;
        if self.whole {
            return place.start == marked.start && place.end == marked.end;
        }
        place.file.s == marked.file.s && place.start <= marked.start && marked.end <= place.end
    }
    pub fn by(&self) -> Expansion {
        self.by.clone()
    }
}

/// `calls`: what invocation.rs found of the error, the places of the call and of the definition. `first`: the place of
/// the error, which begins with token `tok`; `beside`: the others.
pub fn of_error(g: &G, msg: &str, tok: u32, first: &Stretch, beside: &[Labelled], calls: &[Labelled]) -> Vec<Made> {
    let what = if msg.starts_with("the `?` operator") || msg.starts_with("`?` couldn't convert") {
        Some("operator `?`")
    } else {
        (g.tok(tok) == kw(s::AWAIT)).then_some("`await` expression")
    };
    let operator = what.and_then(|what| desugared(g, first.clone(), first.clone(), what));
    let mut toks = std::iter::once(tok).chain(beside.iter().map(|label| label.tok));
    // Names are looked up before a `for` is anything else.
    let of_loop = (!msg.starts_with("cannot find "))
        .then(|| toks.find_map(|tok| of_loop(g, tok)))
        .flatten();
    let unnamed = beside
        .iter()
        .filter(|label| label.label.contains(" opaque type"))
        .filter_map(|label| Stretch::of(g, label.tok, label.extent, ""))
        .filter_map(|place| desugared(g, place.clone(), place, "`impl Trait`"));
    let others = [of_macro(g, calls), of_loop, operator].into_iter().flatten();
    others.chain(unnamed).collect()
}

/// The field at `place` is marked for what `#[derive(..)]` makes of it, whose name for the trait `tr` is at `derive`.
pub fn of_derive(g: &G, tr: TraitId, derive: &Labelled, place: &Stretch) -> Option<Made> {
    let name = g.name(g.traits[tr].name);
    let of_file = tokens_of_file(g, g.traits[tr].tok);
    let word = { of_file }.find(|q| g.tok(*q) == kw(s::MACRO) && g.tok_text(g.tok(q + 1)) == name)?;
    // With the `pub` before it.
    let mut head = Stretch::of(g, word - 1, Extent::UpTo(word + 2), "")?;
    if g.tok(word - 1) != kw(s::PUB) {
        head = Stretch::of(g, word, Extent::UpTo(word + 2), "")?;
    }
    let by = Expansion {
        call: section(g, vec![marked(g, derive.tok, derive.extent)?]),
        name: format!("#[derive({name})]"),
        definition: section(g, vec![Marked::at(head)]),
    };
    Some(Made { place: place.clone(), whole: true, by })
}

fn of_macro(g: &G, calls: &[Labelled]) -> Option<Made> {
    let [call, definition] = calls else { return None };
    let mut by = Expansion {
        call: section(g, vec![marked(g, call.tok, Extent::Call)?]),
        name: String::new(),
        definition: head_of(g, definition.tok)?,
    };
    let name = name_of(g, definition.tok);
    let called = name_called(g, call.tok);
    by.name = format!("{name}!");
    // Another macro was called, and wrote the call of this one.
    if let Some(outer) = (called != name).then(|| definition_of(g, definition.tok, &called)).flatten() {
        let inner = call_within(g, outer, &name)?;
        let of_outer = Expansion { name: format!("{called}!"), definition: head_of(g, outer)?, ..by };
        let mut inner = marked(g, inner, Extent::Call)?;
        inner.expansion = Some(Box::new(of_outer));
        by = Expansion {
            call: section(g, vec![inner]),
            name: format!("{name}!"),
            definition: head_of(g, definition.tok)?,
        };
    }
    Some(Made { place: Stretch::of(g, definition.tok, Extent::Item, "")?, whole: false, by })
}

/// The value that a `for` goes through, if it begins with `tok`.
fn of_loop(g: &G, tok: u32) -> Option<Made> {
    if g.tok(tok - 1) != kw(s::IN) {
        return None;
    }
    let mut start = tok - 1;
    while g.tok(start) != kw(s::FOR) {
        start = match g.tok(start - 1).kind() {
            k::RP | k::RB | k::RC => crate::attr::open_of(g, start - 1),
            k::EOF | k::SEMI => return None,
            _ => start - 1,
        };
    }
    let place = Stretch::of(g, tok, Extent::Scrutinee, "")?;
    desugared(g, place, Stretch::of(g, start, Extent::Expr, "")?, "`for` loop")
}

/// `place` is a part of what `what` is, which stands at `written`.
fn desugared(g: &G, place: Stretch, written: Stretch, what: &str) -> Option<Made> {
    let file = written.file;
    let nowhere = Stretch { file, start: file.s, end: file.s };
    let one = |place| section(g, vec![Marked::at(place)]);
    let by = Expansion {
        call: one(written),
        name: format!("desugaring of {what}"),
        definition: one(nowhere),
    };
    Some(Made { place, whole: true, by })
}

fn marked(g: &G, tok: u32, extent: Extent) -> Option<Marked> {
    Some(Marked::at(Stretch::of(g, tok, extent, "")?))
}

/// The `macro_rules` at `tok` up to its `{`, as `guess_head_span` of rustc.
fn head_of(g: &G, tok: u32) -> Option<crate::excerpt::Section> {
    let mut whole = section(g, vec![marked(g, tok, Extent::Item)?]);
    let mark = &mut whole.marks[0];
    let head = whole.text[mark.start..mark.end].split('{').next().unwrap_or("");
    mark.end = mark.start + head.trim_end().len();
    Some(whole)
}

/// Of the `macro_rules` at `definition`.
fn name_of(g: &G, definition: u32) -> String {
    g.tok_text(g.tok(definition + 2)).to_string()
}

/// `b` of the call `a::b!()` at `tok`.
fn name_called(g: &G, mut tok: u32) -> String {
    while g.tok(tok + 1) == k::PATH {
        tok += 2;
    }
    g.tok_text(g.tok(tok)).to_string()
}

/// The `macro_rules` of this name in the file that has `beside`.
fn definition_of(g: &G, beside: u32, name: &str) -> Option<u32> {
    let is_definition =
        |q: &u32| g.tok(q + 1) == k::BANG && g.tok_text(g.tok(*q)) == "macro_rules" && g.tok_text(g.tok(q + 2)) == name;
    tokens_of_file(g, beside).find(is_definition)
}

/// The tokens of the file that has `beside`, those before it too.
fn tokens_of_file(g: &G, beside: u32) -> impl Iterator<Item = u32> + '_ {
    let mut outermost = beside;
    loop {
        let open = opener(g, outermost);
        if matches!(g.tok(open).kind(), k::EOF) {
            outermost = open + 1;
            break;
        }
        outermost = open;
    }
    (outermost..).take_while(|q| !matches!(g.tok(*q).kind(), k::EOF))
}

/// Where the `macro_rules` at `definition` calls the macro `name`.
fn call_within(g: &G, definition: u32, name: &str) -> Option<u32> {
    let end = g.behind_tree(definition + 3);
    (definition + 3..end).find(|q| g.tok(q + 1) == k::BANG && g.tok_text(g.tok(*q)) == name)
}
