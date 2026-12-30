//! Lints about bodies that rustc only warns of: they are looked for if the program or the command line asks for lints,
//! so `Fx::lnt` is there. What depends on types is noted in `Fx::sures` and told by `settle_advice` once these are
//! known.
use super::*;
use crate::lint::{close, extent, regions};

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
/// Is item `x`, or something around it, deprecated? Whether that matters hangs on who names it.
pub fn may_be_old(g: &G, x: crate::glob::Def) -> bool {
    let Some(at) = crate::collect::def_at(g, x) else { return false };
    g.mine(at) && g.deprecated_by(at).is_some() || crate::collect::item_attr(g, at, "deprecated").is_some()
}
/// The same for item `x`, which is named at `q`.
pub fn old_note(g: &G, x: crate::glob::Def, q: u32) -> Option<String> {
    let at = crate::collect::def_at(g, x)?;
    let by_item = if g.mine(at) { g.deprecated_by(at) } else { None };
    note_of(g, crate::collect::item_attr(g, at, "deprecated"), by_item, !g.mine(at), q)
}
