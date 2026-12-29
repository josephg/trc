//! Lints about bodies that rustc only warns of: they are looked for if the program or the command line asks for lints,
//! so `Fx::lnt` is there. What depends on types is noted in `Fx::sures` and told by `settle_advice` once these are
//! known.
use super::*;
use crate::lint::{begins, close, extent, l, regions, Doubt};

/// Is the version of Rust in `#[deprecated(since = "..")]` still to come?
fn to_come(since: &str) -> bool {
    let mut l = since.split('.').map(|n| n.parse::<u32>());
    match (l.next(), l.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) > (1, 100),
        _ => since == "TBD",
    }
}
/// The items of the program with `#[deprecated]`: where the attribute is, what is in its brackets, and where the item
/// ends.
fn deprecated_items(g: &G) -> Vec<(u32, u32, u32)> {
    let mut items = vec![];
    for (a, b) in regions(g, false) {
        for q in a..b {
            if g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB && g.name_at(q + 2) == Some("deprecated") {
                items.push((q, close(g, q + 1), extent(g, q, b)));
            }
        }
    }
    items.sort_unstable();
    items
}
impl G {
    /// The identifier at `q`.
    pub fn name_at(&self, q: u32) -> Option<&str> {
        let t = self.tok(q);
        (t.kind() == k::IDENT).then(|| self.name(t.payload()))
    }
    /// The attribute that makes what is at `q` deprecated: that of the innermost item around it which has one.
    fn deprecated_by(&self, q: u32) -> Option<(u32, u32)> {
        let items = self.lint.deprecated.get_or_init(|| deprecated_items(self));
        if items.is_empty() {
            return None;
        }
        let q = self.written(q);
        items.iter().rev().find(|x| x.0 <= q && q < x.2).map(|x| (x.0 + 2, x.1))
    }
}

/// What the attribute `deprecated` says, `own` of an item or `by_item` of one around it, if that is a reason to warn at
/// `q`. `lib`: the item is of the library.
fn note_of(g: &G, own: Option<(u32, u32)>, by_item: Option<(u32, u32)>, lib: bool, q: u32) -> Option<String> {
    let (a, b) = own.or(by_item)?;
    let text = |name: &str| {
        (a..b)
            .find(|q| g.name_at(*q) == Some(name) && g.tok(q + 1) == k::EQ && g.tok(q + 2).kind() == k::STR)
            .map(|q| g.lit_str(q + 2).trim_matches('"').to_string())
    };
    if lib && text("since").is_some_and(|s| to_come(&s)) || by_item.is_some() && by_item == g.deprecated_by(q) {
        return None;
    }
    Some(text("note").map_or(String::new(), |n| format!(": {n}")))
}
/// The same for item `x`, which is named at `q`.
pub fn old_note(g: &G, x: crate::glob::Def, q: u32) -> Option<String> {
    let at = crate::collect::def_at(g, x)?;
    let by_item = if g.mine(at) { g.deprecated_by(at) } else { None };
    note_of(g, crate::collect::item_attr(g, at, "deprecated"), by_item, !g.mine(at), q)
}

impl Fx<'_> {
    /// Does a value of type `ty` own the memory that its pointers go to?
    fn owns(&self, ty: Ty) -> bool {
        let g = self.g;
        if ty.is_local() {
            return false;
        }
        if g.is_box(ty) {
            let inner = g.boxed(ty);
            let unsized_ = mods(inner) == 0 && (inner == t::STR || matches!(g.itself(inner), Some(Tk::Slice(_))));
            return unsized_
                || self.adt_of(inner).is_some_and(|a| g.name(g.adts[a].name) == "CStr")
                || self.owns(inner);
        }
        if mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Array(..))) {
            return true;
        }
        let Some(a) = self.adt_of(ty) else { return false };
        let a = &g.adts[a];
        !g.mine(a.tok)
            && matches!(
                g.name(a.name),
                "String" | "Vec" | "CString" | "MaybeUninit" | "Cell" | "UnsafeCell" | "SyncUnsafeCell"
            )
    }
    /// Would the value at `at` become a `to` by itself, also without the cast?
    fn settle_cast(&mut self, at: u32, from: Ty, to: Ty) {
        let g = self.g;
        let (from, to) = (self.norm(from, true), self.norm(to, true));
        if from == t::NEVER {
            return;
        }
        let pointer = |ty: Ty| mods(ty) != 0;
        let trivial = if pointer(from) && pointer(to) {
            let ((from, old), (to, new)) = (self.der(from), self.der(to));
            // `(&x as &dyn A).f()` may say which `f` is meant.
            let upcast = to <= MUTREF && old != new && self.is_object(old) && self.is_object(new);
            if upcast {
                let end = g.skip_ty(at + 1);
                if g.tok(end).kind() == k::RP && g.tok(end + 1) == k::DOT {
                    return;
                }
            }
            let unsized_ = self.is_object(new)
                || matches!(self.lk_any(new), Lt::Slice(_))
                || !new.is_local() && mods(new) == 0 && matches!(g.itself(new), Some(Tk::Slice(_)));
            from <= MUTREF && (to <= MUTREF || old == new || unsized_)
        } else if pointer(from) || pointer(to) {
            false
        } else {
            // What is no number and no fn pointer cannot be cast to anything else than what it is.
            from == to || !(is_int(to) || is_float(to) || to == t::CHAR || to == t::BOOL)
        };
        if !trivial {
            return;
        }
        let number = |ty: Ty| is_int(ty) || is_float(ty);
        let numeric = number(from) && number(to);
        let (lint, what) = if numeric {
            (l::trivial_numeric_casts, "trivial numeric cast")
        } else {
            (l::trivial_casts, "trivial cast")
        };
        denied::found(g, begins(g, at - 1), lint, format!("{what}: `{}` as `{}`", self.tn(from), self.tn(to)));
    }
    /// The types are known now.
    #[cold]
    pub(super) fn settle_advice(&mut self, q: u32, o: Doubt, ty: Ty, x: i64) {
        let g = self.g;
        let ty = self.norm(ty, true);
        let (outer, inner) = if mods(ty) != 0 { self.der(ty) } else { (0, ty) };
        let is_ref = matches!(outer, REF | MUTREF);
        match o {
            Doubt::Pointed => {
                if self.owns(ty) {
                    denied::found(
                        g,
                        q,
                        l::dangling_pointers_from_temporaries,
                        format!(
                            "this creates a dangling pointer because temporary `{}` is dropped at end of statement",
                            self.tn(ty)
                        ),
                    );
                }
            }
            Doubt::Given => {
                let (name, lint) = match (x == 0, is_ref) {
                    (true, true) => ("drop", l::dropping_references),
                    (true, false) => ("drop", l::dropping_copy_types),
                    (false, true) => ("forget", l::forgetting_references),
                    (false, false) => ("forget", l::forgetting_copy_types),
                };
                if !is_ref && (ty.is_local() || self.builtin(COPY, ty) == Answer::No) {
                    return;
                }
                let what = if is_ref {
                    "a reference instead of an owned value"
                } else {
                    "a value that implements `Copy`"
                };
                denied::found(g, q, lint, format!("calls to `std::mem::{name}` with {what} does nothing"));
            }
            Doubt::Iterated => {
                let Some(a) = self.adt_of(if is_ref { inner } else { ty }) else {
                    return;
                };
                let what = if g.is_lang(a, La::OPTION) {
                    "an `Option`"
                } else if g.is_lang(a, La::RESULT) {
                    "a `Result`"
                } else {
                    return;
                };
                denied::found(
                    g,
                    q,
                    l::for_loops_over_fallibles,
                    format!("for loop over {what}. This is more readably written as an `if let` statement"),
                );
            }
            Doubt::Cast => self.settle_cast(q, ty, Ty::of_bits(x as u32)),
            Doubt::Doubled => self.settle_double(q, ty, Ty::of_bits(x as u32)),
            Doubt::Mapped => {
                if ty == t::UNIT {
                    denied::found(g, q, l::map_unit_fn, "`Iterator::map` call that discard the iterator's values");
                }
            }
            _ => unreachable!("{o:?} is told elsewhere"),
        }
    }
}
