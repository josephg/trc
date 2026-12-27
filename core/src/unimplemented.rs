//! What rustc says where a type does not implement a trait: the first line, what stands beside the place, and what it
//! explains below. The words are those of `#[rustc_on_unimplemented]` in its library and of
//! `report_selection_error` (MIT or Apache-2.0). Only for errors.
use crate::fail::{Labelled, Remark, Unmet};
use crate::glob::*;
use crate::labels::Derived;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::wording::{param_names, with_names, PARAM};

/// A trait of the library that has words of its own. `{0}` is the type, `{1}` the first argument of the trait, or
/// `Self`, if that is what it is by default.
struct Words {
    of: &'static str,
    message: &'static str,
    /// Empty if there is none.
    label: &'static str,
}

const fn words(of: &'static str, message: &'static str, label: &'static str) -> Words {
    Words { of, message, label }
}

const WORDS: &[Words] = &[
    words("PartialEq", "can't compare `{0}` with `{1}`", "no implementation for `{0} == {1}`"),
    words("PartialOrd", "can't compare `{0}` with `{1}`", "no implementation for `{0} < {1}` and `{0} > {1}`"),
    words("Debug", "`{0}` doesn't implement `Debug`", ""),
    words("Display", "`{0}` doesn't implement `std::fmt::Display`", ""),
    words("Future", "`{0}` is not a future", "`{0}` is not a future"),
    words("IntoFuture", "`{0}` is not a future", "`{0}` is not a future"),
    words("Step", "`std::ops::Range<{0}>` is not an iterator", "`Range<{0}>` is not an iterator"),
    words(
        "Sum",
        "a value of type `{0}` cannot be made by summing an iterator over elements of type `{1}`",
        "value of type `{0}` cannot be made by summing a `std::iter::Iterator<Item={1}>`",
    ),
    words(
        "Product",
        "a value of type `{0}` cannot be made by multiplying all elements of type `{1}` from an iterator",
        "value of type `{0}` cannot be made by multiplying all elements from a `std::iter::Iterator<Item={1}>`",
    ),
    words(
        "FromIterator",
        "a value of type `{0}` cannot be built from an iterator over elements of type `{1}`",
        "value of type `{0}` cannot be built from `std::iter::Iterator<Item={1}>`",
    ),
    words("Iterator", "`{0}` is not an iterator", "`{0}` is not an iterator"),
    words("IntoIterator", "`{0}` is not an iterator", "`{0}` is not an iterator"),
    words("Send", "`{0}` cannot be sent between threads safely", "`{0}` cannot be sent between threads safely"),
    words("Sync", "`{0}` cannot be shared between threads safely", "`{0}` cannot be shared between threads safely"),
    words(
        "Sized",
        "the size for values of type `{0}` cannot be known at compilation time",
        "doesn't have a size known at compile-time",
    ),
    words("MetaSized", "the size for values of type `{0}` cannot be known", "doesn't have a known size"),
    words("PointeeSized", "values of type `{0}` may or may not have a size", "may or may not have a known size"),
    words("StructuralPartialEq", "the type `{0}` does not `#[derive(PartialEq)]`", ""),
    words("Unpin", "`{0}` cannot be unpinned", ""),
    words("Destruct", "can't drop `{0}`", ""),
    words("Tuple", "`{0}` is not a tuple", ""),
    words("ConstParamTy_", "`{0}` can't be used as a const parameter type", ""),
    words("Add", "cannot add `{1}` to `{0}`", "no implementation for `{0} + {1}`"),
    words("Sub", "cannot subtract `{1}` from `{0}`", "no implementation for `{0} - {1}`"),
    words("Mul", "cannot multiply `{0}` by `{1}`", "no implementation for `{0} * {1}`"),
    words("Div", "cannot divide `{0}` by `{1}`", "no implementation for `{0} / {1}`"),
    words("Rem", "cannot calculate the remainder of `{0}` divided by `{1}`", "no implementation for `{0} % {1}`"),
    words("AddAssign", "cannot add-assign `{1}` to `{0}`", "no implementation for `{0} += {1}`"),
    words("SubAssign", "cannot subtract-assign `{1}` from `{0}`", "no implementation for `{0} -= {1}`"),
    words("MulAssign", "cannot multiply-assign `{0}` by `{1}`", "no implementation for `{0} *= {1}`"),
    words("DivAssign", "cannot divide-assign `{0}` by `{1}`", "no implementation for `{0} /= {1}`"),
    words(
        "RemAssign",
        "cannot calculate and assign the remainder of `{0}` divided by `{1}`",
        "no implementation for `{0} %= {1}`",
    ),
    words("BitAnd", "no implementation for `{0} & {1}`", "no implementation for `{0} & {1}`"),
    words("BitOr", "no implementation for `{0} | {1}`", "no implementation for `{0} | {1}`"),
    words("BitXor", "no implementation for `{0} ^ {1}`", "no implementation for `{0} ^ {1}`"),
    words("Shl", "no implementation for `{0} << {1}`", "no implementation for `{0} << {1}`"),
    words("Shr", "no implementation for `{0} >> {1}`", "no implementation for `{0} >> {1}`"),
    words("BitAndAssign", "no implementation for `{0} &= {1}`", "no implementation for `{0} &= {1}`"),
    words("BitOrAssign", "no implementation for `{0} |= {1}`", "no implementation for `{0} |= {1}`"),
    words("BitXorAssign", "no implementation for `{0} ^= {1}`", "no implementation for `{0} ^= {1}`"),
    words("ShlAssign", "no implementation for `{0} <<= {1}`", "no implementation for `{0} <<= {1}`"),
    words("ShrAssign", "no implementation for `{0} >>= {1}`", "no implementation for `{0} >>= {1}`"),
    words("Index", "the type `{0}` cannot be indexed by `{1}`", "`{0}` cannot be indexed by `{1}`"),
    words("IndexMut", "the type `{0}` cannot be mutably indexed by `{1}`", "`{0}` cannot be mutably indexed by `{1}`"),
    words(
        "SliceIndex",
        "the type `{1}` cannot be indexed by `{0}`",
        "slice indices are of type `usize` or ranges of `usize`",
    ),
    words(
        "UnwindSafe",
        "the type `{0}` may not be safely transferred across an unwind boundary",
        "`{0}` may not be safely transferred across an unwind boundary",
    ),
    words(
        "RefUnwindSafe",
        "the type `{0}` may contain interior mutability and a reference may not be safely transferable across a \
         catch_unwind boundary",
        "`{0}` may contain interior mutability and a reference may not be safely transferable across a \
         catch_unwind boundary",
    ),
    words("TransmuteFrom", "`{1}` cannot be safely transmuted into `{0}`", ""),
];

impl G {
    /// The first line where type `me` does not implement trait `tr` with the other arguments `args`, all as text.
    #[cold]
    pub fn unmet_text(&self, tr: TraitId, me: &str, args: &[String]) -> String {
        let t = &self.traits[tr];
        let name = self.name(t.name);
        if let Some(words) = self.words_of(t) {
            return words.message.replace("{0}", me).replace("{1}", args.first().map_or(me, |x| x));
        }
        if let Some(text) = self.own_words(t, "message") {
            return filled(self, t, &text, me, args);
        }
        if matches!(tr, FN | FNMUT | FNONCE) {
            return format!("expected `{name}{}` signature, found `{me}`", of_call(args));
        }
        let (name, args) = (self.trimmed_path(mkdef(d::TRAIT, tr.bits())), crate::wording::listed(&args));
        format!("the trait bound `{me}: {name}{args}` is not satisfied")
    }
}

impl G {
    /// The first line and the label where type `me` does not implement `tr`, if that has words of its own.
    pub fn own_words_for(&self, tr: TraitId, me: &str) -> Option<(String, String)> {
        let of = &self.traits[tr];
        if let Some(words) = self.words_of(of) {
            let with_type = |text: &str| text.replace("{0}", me).replace("{1}", me);
            return Some((with_type(words.message), with_type(words.label)));
        }
        let message = self.own_words(of, "message")?;
        let label = self.own_words(of, "label").unwrap_or_default();
        Some((filled(self, of, &message, me, &[]), filled(self, of, &label, me, &[])))
    }
    fn words_of(&self, t: &Trait) -> Option<&'static Words> {
        let name = self.name(t.name);
        WORDS.iter().find(|words| words.of == name).filter(|_| self.in_lib(t.module))
    }
    /// What `#[diagnostic::on_unimplemented(message = "..")]` of trait `t` says, or another word than `message`.
    fn own_words(&self, t: &Trait, what: &str) -> Option<String> {
        if t.tok == 0 || self.in_lib(t.module) {
            return None;
        }
        let head = (1..t.tok).rev().find(|q| self.tok(*q) == kw(s::TRAIT))?;
        let mut start = head;
        while matches!(self.tok(start - 1).kind(), k::KW | k::IDENT | k::RP) {
            start = if self.tok(start - 1).kind() == k::RP {
                crate::lint::open(self, start - 1)
            } else {
                start - 1
            };
        }
        while self.tok(start - 1).kind() == k::RB {
            let from = crate::lint::open(self, start - 1);
            let names = |q: u32, name: &str| self.tok(q).kind() == k::IDENT && self.name(self.tok(q).payload()) == name;
            let is = (from..start).any(|q| names(q, "on_unimplemented") || names(q, "rustc_on_unimplemented"));
            // Not one within `on(..)`, which is for some types.
            let mut q = from + 1;
            let mut depth = 0;
            while is && q + 2 < start {
                match self.tok(q).kind() {
                    k::LP if depth == 1 => q += self.tok(q).payload(),
                    k::LP => depth += 1,
                    _ => {}
                }
                if names(q, what) && self.tok(q + 1) == k::EQ && self.tok(q + 2).kind() == k::STR {
                    let text = crate::lex::str_bytes(self.lit(self.tok(q + 2).payload()), 0);
                    return Some(String::from_utf8_lossy(&text).into());
                }
                q += 1;
            }
            start = from - 1;
        }
        None
    }
}

/// The parameters of `Fn` and its kin as they are written.
fn of_call(args: &[String]) -> String {
    match args.first() {
        None => "()".into(),
        Some(given) if given.starts_with('(') => given.replace(",)", ")"),
        Some(given) => format!("({given})"),
    }
}

/// `text` of trait `t` with the types for `{Self}` and the parameters.
fn filled(g: &G, t: &Trait, text: &str, me: &str, args: &[String]) -> String {
    let mut out = text.replace("{Self}", me).replace("{This}", g.name(t.name));
    if t.gt != 0 {
        for (i, name) in param_names(g, t.gt).iter().filter(|name| !name.starts_with('\'')).enumerate() {
            out = out.replace(&format!("{{{name}}}"), args.get(i).map_or(me, |x| x));
        }
    }
    out.replace("{{", "{").replace("}}", "}")
}

/// What stands beside the place, and the explanation below. `derives`: is a `#[derive]` proposed?
#[cold]
pub fn explained(g: &G, unmet: &Unmet, tok: u32, derives: bool) -> Derived {
    // The label is about what the first line tells, the explanation about what is missing for that.
    let told = unmet.told.as_deref().unwrap_or(unmet);
    let of = &g.traits[told.tr];
    if of.is(crate::builtin::La::TRANSMUTE) {
        // marks.txt says what is in the way of a safe `transmute`.
        return Derived::default();
    }
    let name = with_names(g, &told.name, tok);
    let args: Vec<String> = told.args.iter().map(|arg| with_names(g, arg, tok)).collect();
    let is_loop = g.name(of.name) == "IntoIterator" && g.in_lib(of.module);
    let label = match g.words_of(of) {
        _ if is_loop && name.starts_with("RangeTo<") => {
            "if you meant to iterate until a value, add a starting value".into()
        }
        _ if is_loop && name.starts_with("RangeToInclusive<") => {
            "if you meant to iterate until a value (including it), add a starting value".into()
        }
        _ if is_loop => format!("`{name}` is not an iterator{}", how_to_iterate(&name)),
        _ if told.is_formatted && g.name(of.name) == "Display" => {
            let hint = if is_path(&name) {
                "; call `.display()` on it"
            } else {
                ""
            };
            format!("`{name}` cannot be formatted with the default formatter{hint}")
        }
        _ if told.is_formatted && g.name(of.name) == "Debug" => {
            format!("`{name}` cannot be formatted using `{{:?}}` because it doesn't implement `Debug`")
        }
        _ if matches!(told.tr, FN | FNMUT | FNONCE) => g.unmet_text(told.tr, &name, &args),
        Some(words) => words.label.replace("{0}", &name).replace("{1}", args.first().unwrap_or(&name)),
        None => {
            let own = g.own_words(of, "label");
            own.map_or(String::new(), |text| filled(g, of, &text, &name, &args))
        }
    };
    let of = &g.traits[unmet.tr];
    let args: Vec<String> = unmet.args.iter().map(|arg| with_names(g, arg, tok)).collect();
    // What cannot be iterated over is no iterator, and only that could be turned into one.
    let wanted: &str = match g.name(of.name) {
        "Display" if g.in_lib(of.module) => "std::fmt::Display",
        _ if is_loop => "Iterator",
        _ => &unmet.of,
    };
    let listed = if matches!(unmet.tr, FN | FNMUT | FNONCE) {
        of_call(&args)
    } else {
        crate::wording::listed(&args)
    };
    let is_unstable = g.in_lib(of.module) && crate::stability::is_marked_unstable(g, unmet.tr);
    let what = if is_unstable {
        "nightly-only, unstable trait"
    } else {
        "trait"
    };
    let why = format!("the {what} `{wanted}{listed}` is not implemented for `{name}`");
    let why = match &unmet.within {
        Some(whole) => format!("within `{}`, {why}", with_names(g, whole, tok)),
        None => why,
    };
    // Beside a `?` a note of its own shows that.
    let is_shown = crate::fx::question_mark::converts(g, tok, unmet.tr);
    let definition = definition(g, unmet).filter(|_| !derives && !is_shown && unmet.borrowed.is_none());
    let is_param = unmet.name.starts_with(PARAM) && name.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric());
    if label.is_empty() && definition.is_none() {
        return Derived { label: Some(why), notes: notes(g, unmet, derives), ..Derived::default() };
    }
    let explains = label.is_empty() || !is_param;
    let help = Remark {
        level: "help",
        text: why,
        places: definition.into_iter().collect(),
        ..Remark::default()
    };
    let label = if label.is_empty() {
        "unsatisfied trait bound".into()
    } else {
        label
    };
    let mut notes = notes(g, unmet, derives);
    if is_loop {
        let text = format!("required for `{name}` to implement `IntoIterator`");
        notes.push(Remark { level: "note", text, ..Remark::default() });
    }
    Derived {
        label: Some(label),
        remark: explains.then_some(help),
        notes,
        ..Derived::default()
    }
}

/// The type, if it is one of this program.
fn definition(g: &G, unmet: &Unmet) -> Option<Labelled> {
    let adt = match unmet.me {
        None => crate::labels::own_type(g, &unmet.name)?,
        Some(me) => g.adt(me).filter(|_| mods(me) == 0)?,
    };
    let is_own = adt.is_written() && g.own_adts().any(|i| g.adts[i].tok == adt.tok);
    let tok = crate::labels::head_of(g, Some(adt.tok).filter(|_| is_own)?);
    Some(Labelled { tok, extent: Extent::Definition, label: String::new() })
}

/// What makes an iterator of a type that is none.
fn how_to_iterate(name: &str) -> &'static str {
    if name == "&str" || name == "String" {
        "; try calling `.chars()` or `.bytes()`"
    } else if name.starts_with("&[") {
        "; try calling `.iter()`"
    } else if name.starts_with("Vec<") || name.starts_with('[') {
        "; try calling `.into_iter()` or `.iter()`"
    } else {
        ""
    }
}

/// What was meant perhaps by a number or by a range without its start.
fn range_instead(name: &str) -> Option<String> {
    let is_number = matches!(name, "{integer}" | "{float}" | "usize" | "isize")
        || name.len() <= 4 && name.starts_with(['u', 'i', 'f']) && name[1..].bytes().all(|c| c.is_ascii_digit());
    let ranges = if is_number {
        "if you want to iterate between `start` until a value `end`, use the exclusive range syntax `start..end` or \
         the inclusive range syntax `start..=end`"
    } else if name.starts_with("RangeTo<") {
        "`..end` is a `RangeTo`, which cannot be iterated on; you might have meant to have a bounded `Range`: `0..end`"
    } else if name.starts_with("RangeToInclusive<") {
        "`..=end` is a `RangeToInclusive`, which cannot be iterated on; you might have meant to have a bounded \
         `RangeInclusive`: `0..=end`"
    } else {
        return None;
    };
    Some(ranges.into())
}

fn is_path(name: &str) -> bool {
    matches!(name, "Path" | "PathBuf")
}

/// The notes that belong to the trait.
fn notes(g: &G, unmet: &Unmet, derives: bool) -> Vec<Remark> {
    let of = &g.traits[unmet.tr];
    let name = &unmet.name;
    let text = match g.name(of.name) {
        _ if !g.in_lib(of.module) => g.own_words(of, "note").map(|text| filled(g, of, &text, name, &unmet.args)),
        "Debug" if !derives && definition(g, unmet).is_some() => {
            Some(format!("add `#[derive(Debug)]` to `{name}` or manually `impl Debug for {name}`"))
        }
        "Sync" => lock_instead(name),
        "IntoIterator" => range_instead(name),
        "Iterator" if g.name(g.traits[unmet.asked].name) == "IntoIterator" => range_instead(name),
        "Step" => Some(
            "`Range` only implements `Iterator` for select types in the standard library, particularly integers; to see \
             the full list of types, see the documentation for the unstable `Step` trait"
                .into(),
        ),
        "Fn" | "FnMut" | "FnOnce" if of_call(&unmet.args) == "()" => {
            Some(format!("wrap the `{name}` in a closure with no arguments: `|| {{ /* code */ }}`"))
        }
        _ => None,
    };
    let note = |text| Remark { level: "note", text, ..Remark::default() };
    let mut all: Vec<Remark> = text.map(note).into_iter().collect();
    if unmet.is_formatted && g.name(of.name) == "Display" {
        if is_path(name) {
            all.push(note(
                "call `.display()` or `.to_string_lossy()` to safely print paths, as they may contain non-Unicode data"
                    .into(),
            ));
        }
        let other = "in format strings you may be able to use `{:?}` (or `{:#?}` for pretty-print) instead";
        all.push(note(other.into()));
    }
    all
}

/// What several threads can use instead of a `Cell`.
fn lock_instead(name: &str) -> Option<String> {
    let instead = if name.starts_with("RefCell<") {
        "`std::sync::RwLock` instead".to_string()
    } else {
        let of = name.strip_prefix("Cell<")?.strip_suffix('>')?;
        let numbers = ["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize", "bool"];
        if numbers.contains(&of) {
            let atomic = format!("Atomic{}{}", of[..1].to_uppercase(), &of[1..]);
            format!("`std::sync::RwLock` or `std::sync::atomic::{atomic}` instead")
        } else {
            "`std::sync::RwLock`".into()
        }
    };
    Some(format!("if you want to do aliasing and mutation between multiple threads, use {instead}"))
}
