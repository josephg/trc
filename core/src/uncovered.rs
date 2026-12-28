//! The error for a `match` or another pattern that leaves values out: which, where their type is defined, and an arm
//! that takes them.
use super::witnesses::{Special, Witness};
use super::*;
use crate::fail::{Edit, Labelled, Remark};
use crate::marks::Extent;

fn note(text: String) -> Remark {
    Remark { level: "note", text, ..Remark::default() }
}

/// "`A`, `B` and `C`", or the first three and how many more.
fn joined(witnesses: &[Witness]) -> String {
    let quoted = |witnesses: &[Witness]| {
        let all: Vec<String> = witnesses.iter().map(|x| format!("`{}`", x.text)).collect();
        all.join(", ")
    };
    match witnesses {
        [one] => format!("`{}`", one.text),
        [first @ .., last] if first.len() < 4 && witnesses.len() < 4 => {
            format!("{} and `{}`", quoted(first), last.text)
        }
        _ => format!("{} and {} more", quoted(&witnesses[..3]), witnesses.len() - 3),
    }
}

/// White space at the start of the line with token `q`.
pub fn indentation(g: &G, q: u32) -> String {
    let at = g.offset(g.srcpos(q));
    let start = g.src[..at]
        .iter()
        .rposition(|c| *c == b'\n' || *c == 0)
        .map_or(0, |newline| newline + 1);
    let is_space = |c: &&u8| matches!(**c, b' ' | b'\t');
    g.src[start..at].iter().take_while(is_space).map(|c| *c as char).collect()
}

/// An arm of a `match`: its first token, that behind its pattern, and that behind it without the comma.
struct Given {
    start: u32,
    has_guard: bool,
    is_name: bool,
    end: u32,
}

/// The `{` of the `match` that looks at `at`, and its arms.
fn arms(g: &G, at: u32) -> Option<(u32, Vec<Given>)> {
    guard(|| {
        let open = crate::marks::behind(g, at, Extent::Scrutinee, "");
        if g.tok(open).kind() != k::LC {
            return None;
        }
        let close = open + g.tok(open).payload();
        let mut given = vec![];
        let mut q = open + 1;
        while q < close {
            let mut start = q;
            while g.tok(start) == k::HASH {
                start = g.behind_tree(start + 1);
            }
            start += (g.tok(start) == k::OR) as u32;
            let pattern_end = g.skip_alts(start);
            let behind = g.skip_arm(start, close);
            let is_word = g.tok(start).kind() == k::IDENT || g.tok(start) == kw(s::UNDERSCORE);
            given.push(Given {
                start,
                has_guard: g.tok(pattern_end) == kw(s::IF),
                is_name: is_word && pattern_end == start + 1,
                end: behind - (g.tok(behind - 1) == k::COMMA) as u32,
            });
            q = behind;
        }
        Some((open, given))
    })
    .ok()
    .flatten()
}

/// The arm for what is missing, as an edit of the text.
fn new_arm(g: &G, at: u32, open: u32, given: &[Given], arm: &str) -> Option<Edit> {
    let line = |q: u32| g.place(g.srcpos(q)).0;
    if open >= crate::X0 {
        return None;
    }
    let Some(last) = given.last() else {
        let indent = indentation(g, at);
        let close = open + g.tok(open).payload();
        let with = format!(" {{\n{indent}    {arm},\n{indent}}}");
        return Some(Edit { from: open, to: close + 1, is_behind: true, with });
    };
    let is_multiline = match given {
        [_] => {
            let next = last.end + (g.tok(last.end) == k::COMMA) as u32;
            line(last.end - 1) != line(next)
        }
        [.., previous, last] => line(previous.end - 1) != line(last.start),
        [] => false,
    };
    let space = if is_multiline {
        format!("\n{}", indentation(g, last.start))
    } else {
        " ".into()
    };
    Some(Edit::behind(last.end - 1, format!(",{space}{arm}")))
}

impl Fx<'_> {
    /// Where the enum is defined that is looked at, and those of its variants that are missing.
    fn defined_here(&self, ty: Ty, witnesses: &[Witness]) -> Option<Remark> {
        let g = self.g;
        let mut inner = self.sh(ty);
        while mods(inner) != 0 {
            inner = g.deref(inner).1;
        }
        let a = g.adt(inner)?;
        let mut variants: Vec<VariantId> = vec![];
        for v in witnesses.iter().take(5).flat_map(|x| &x.variants) {
            let is_own = a.variants.run(a.nvariants).any(|own| own == *v);
            if a.is_enum() && is_own && !variants.contains(v) {
                variants.push(*v);
            }
        }
        // The text of a library is not at hand.
        if !g.mine(a.tok) {
            return None;
        }
        let marked = |tok: u32, label: &str| Labelled { tok, extent: Extent::Token, label: label.into() };
        let mut places = vec![marked(crate::attr::head_of(g, a.tok - 1) + 1, "")];
        let of_variant = |v: &VariantId| marked(crate::attr::variant_at(g, a, v.behind(a.variants)), "not covered");
        places.extend(variants.iter().map(of_variant));
        Some(Remark { places, ..note(format!("`{}` defined here", g.tyname(inner))) })
    }

    /// Why some types need `_`.
    fn special_types(&self, first: &Witness) -> Vec<Remark> {
        let mut seen: Vec<Ty> = vec![];
        let mut notes = vec![];
        for &(ty, why) in &first.special {
            if seen.contains(&ty) {
                continue;
            }
            seen.push(ty);
            let name = self.g.tyname(ty);
            let open_ranges = "so half-open ranges are necessary to match exhaustively";
            let text = match why {
                Special::Beyond if ty == t::USIZE => {
                    format!("`{name}::MAX` is not treated as exhaustive, {open_ranges}")
                }
                Special::Beyond => {
                    format!("`{name}::MIN` and `{name}::MAX` are not treated as exhaustive, {open_ranges}")
                }
                Special::Open if ty == t::STR => {
                    "`&str` cannot be matched exhaustively, so a wildcard `_` is necessary".into()
                }
                Special::Open if self.g.adt(ty).is_some() => {
                    format!(
                        "`{name}` is marked as non-exhaustive, so a wildcard `_` is necessary to match exhaustively"
                    )
                }
                Special::Open => continue,
                Special::Empty => {
                    format!("`{name}` is uninhabited but is not being matched by value, so a wildcard `_` is required")
                }
            };
            notes.push(note(text));
        }
        notes
    }

    /// The `match` that looks at the value of type `ty` at `at` does not take these.
    #[cold]
    pub(super) fn uncovered(&self, at: u32, ty: Ty, witnesses: &[Witness]) -> CompileError {
        let g = self.g;
        let given = arms(g, at);
        let is_empty = given.as_ref().is_some_and(|(_, arms)| arms.is_empty());
        let is_enum = g.adt(ty).is_some_and(|a| a.is_enum() && a.nvariants != 0);
        // Of no arm at all and a type that has no variants to name only that is said.
        let is_bare = is_empty && !is_enum;
        let all = joined(witnesses);
        let plural = if witnesses.len() == 1 { "" } else { "s" };
        let mut e = if is_bare {
            CompileError::new(at, format!("non-exhaustive patterns: type `{}` is non-empty", g.tyname(ty))).unlabelled()
        } else {
            CompileError::new(at, format!("non-exhaustive patterns: {all} not covered"))
                .label(format!("pattern{plural} {all} not covered"))
        };
        e = e.with_code(4).marking(Extent::Scrutinee);
        let mut remarks: Vec<Remark> = self.defined_here(ty, witnesses).into_iter().collect();
        remarks.push(note(format!("the matched value is of type `{}`", g.tyname(ty))));
        if !is_empty {
            remarks.extend(self.special_types(&witnesses[0]));
        }
        if mods(ty) != 0 && self.has_none(g.deref(ty).1) {
            remarks.push(note("references are always considered inhabited".into()));
        }
        let names_all = !is_bare && witnesses.len() < 4;
        let texts: Vec<&str> = witnesses.iter().map(|x| &x.text[..]).collect();
        let pattern = if names_all { texts.join(" | ") } else { "_".into() };
        let arm = format!("{pattern} => todo!()");
        let edit = given.as_ref().and_then(|(open, given)| new_arm(g, at, *open, given, &arm));
        let several = if witnesses.len() > 1 && names_all && edit.is_some() {
            ", a match arm with multiple or-patterns"
        } else {
            ""
        };
        let shown = match (witnesses.len(), edit.is_some()) {
            _ if is_bare && edit.is_some() => " as shown",
            _ if is_bare => "",
            (1, true) => " or an explicit pattern as shown",
            (1, false) => " or an explicit pattern",
            (_, true) => " as shown, or multiple match arms",
            (_, false) => " or multiple match arms",
        };
        let takes_all = |arm: &Given| arm.has_guard && arm.is_name;
        if given.is_some_and(|(_, given)| given.iter().any(takes_all)) {
            remarks.push(note("match arms with guards don't count towards exhaustivity".into()));
        }
        remarks.push(Remark {
            level: "help",
            text: format!(
                "ensure that all possible cases are being handled by adding a match arm with a wildcard \
                 pattern{several}{shown}"
            ),
            ways: edit.into_iter().map(|edit| vec![edit]).collect(),
            applicability: crate::fail::Applicability::HasPlaceholders,
            ..Remark::default()
        });
        for remark in remarks {
            e = e.remark(remark);
        }
        e
    }

    /// The pattern of a `let`, a parameter or a `for` at `at` does not take these.
    #[cold]
    pub(super) fn refutable(&self, at: u32, ty: Ty, place: &str, witnesses: &[Witness]) -> CompileError {
        let g = self.g;
        let all = joined(witnesses);
        let plural = if witnesses.len() == 1 { "" } else { "s" };
        let mut e = CompileError::new(at, format!("refutable pattern in {place}"))
            .with_code(5)
            .label(format!("pattern{plural} {all} not covered"));
        let is_let = g.tok(at - 1) == kw(s::LET);
        if is_let {
            e = e
                .note(
                    "`let` bindings require an \"irrefutable pattern\", like a `struct` or an `enum` with only one \
                     variant",
                )
                .note("for more information, visit https://doc.rust-lang.org/book/ch19-02-refutability.html");
        }
        if let Some(remark) = self.defined_here(ty, witnesses) {
            e = e.remark(remark);
        }
        e = e.note(format!("the matched value is of type `{}`", g.tyname(ty)));
        if is_let {
            if let Some(remark) = guard(|| other_let(g, at, witnesses.len())).ok().flatten() {
                e = e.remark(remark);
            }
            if g.tok(at).kind() == k::INT && g.tok(at + 1).kind() != k::DOT2 {
                e = e.remark(Remark {
                    level: "help",
                    text: "alternatively, you could prepend the pattern with an underscore to define a new named \
                           variable; identifiers cannot begin with digits"
                        .into(),
                    ways: vec![vec![Edit { from: at, to: at, is_behind: false, with: "_".into() }]],
                    applicability: crate::fail::Applicability::MaybeIncorrect,
                    ..Remark::default()
                });
            }
        }
        e
    }
}

/// `let .. else` for a pattern at `at` that binds something, `if let` for another.
fn other_let(g: &G, at: u32, count: usize) -> Option<Remark> {
    let pattern_end = g.skip_alts(at);
    let end = g.stmt_end(at - 1);
    let last = if g.tok(end - 1) == k::SEMI { end - 2 } else { end - 1 };
    if !(pattern_end..last).any(|q| g.tok(q) == k::EQ) {
        return None;
    }
    let is_binding = |q: u32| {
        let t = g.tok(q);
        t.kind() == k::IDENT
            && g.name(t.payload()).starts_with(|c: char| c.is_lowercase() || c == '_')
            && !matches!(g.tok(q + 1).kind(), k::PATH | k::LP | k::LC | k::COLON)
            && g.tok(q - 1) != k::PATH
    };
    let others = if count == 1 {
        "variant that isn't"
    } else {
        "variants that aren't"
    };
    let (text, way) = if (at..pattern_end).any(is_binding) {
        (
            format!("you might want to use `let...else` to handle the {others} matched"),
            vec![Edit::behind(last, " else { todo!() }")],
        )
    } else {
        let start = Edit { from: at - 1, to: at - 1, is_behind: false, with: "if ".into() };
        (
            format!("you might want to use `if let` to ignore the {others} matched"),
            vec![start, Edit::behind(last, " { todo!() }")],
        )
    };
    Some(Remark {
        level: "help",
        text,
        ways: vec![way],
        applicability: crate::fail::Applicability::HasPlaceholders,
        ..Remark::default()
    })
}
