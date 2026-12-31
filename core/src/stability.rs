//! Where an item of a library is written and what its attributes say, above all whether it needs a feature that the
//! crate which names it does not have.
use crate::{attr, glob::*, lex::*, mac::*};

/// Is `x` an item of another crate?
#[inline]
pub fn older(g: &G, x: Def) -> bool {
    let (i, b) = (di(x) as u32, &g.base);
    match dk(x) {
        d::FN => i < b.fns.bits(),
        d::MOD => ModId::of(x) < g.staged.peek(),
        d::TYPE => match g.itself(x.ty()) {
            Some(Tk::Struct(a) | Tk::Enum(a)) => a < b.adts,
            _ => false,
        },
        d::CONST => i < b.consts.bits(),
        d::TRAIT => i < b.traits.bits(),
        d::ALIAS => i < b.aliases.bits(),
        d::CTOR => i < b.adts.bits(),
        d::VARIANT => g.variants[VariantId::of(x)].adt < b.adts,
        _ => false,
    }
}
/// Where item `x` of another crate is: at its keyword, or at the name of a variant.
#[cold]
pub fn def_at(g: &G, x: Def) -> Option<u32> {
    let i = di(x);
    let back = |mut q: u32, w: u32| {
        while q != 0 && g.tok(q) != kw(w) {
            q -= 1;
        }
        q
    };
    let q = match dk(x) {
        d::FN => back(g.fns[FnId::new(i)].sig, s::FN),
        d::TYPE => {
            let a = g.adt(x.ty())?;
            if a.tok == 0 {
                return None;
            }
            attr::name_at(g, a) - 1
        }
        d::VARIANT => {
            let v = &g.variants[VariantId::of(x)];
            let a = &g.adts[v.adt];
            if a.tok == 0 {
                return None;
            }
            variant_at(g, attr::name_at(g, a), v.name)?
        }
        d::ALIAS => back(g.aliases[AliasId::of(x)].tok, s::TYPE),
        d::TRAIT => back(g.traits[TraitId::new(i)].tok, s::TRAIT),
        d::CONST => back(
            g.consts[ConstId::new(i)].tok,
            if !g.consts[ConstId::new(i)].kind.is_static() {
                s::CONST
            } else {
                s::STATIC
            },
        ),
        d::MOD => back(g.modules[ModId::of(x)].tok, s::MOD),
        _ => return None,
    };
    (q != 0).then_some(q)
}
/// The attribute `unstable` of item `x` of another crate, or else that of the trait or the file it is in.
#[cold]
pub fn mark(g: &G, x: Def) -> Option<(u32, u32)> {
    if dk(x) == d::MOD && ModId::of(x) >= g.old.modules {
        if let Some(c) = g.crates.iter().find(|c| c.root == ModId::of(x)) {
            return inner_attr(g, c.tok, "unstable");
        }
    }
    let q = def_at(g, x)?;
    let r = item_attr(g, q, "unstable");
    if r.is_some() || dk(x) == d::MOD || item_attr(g, q, "stable").is_some() {
        return r;
    }
    if dk(x) == d::FN {
        if let Some(t) = g.fns[FnId::of(x)].of_trait() {
            return mark(g, mkdef(d::TRAIT, t.bits()));
        }
    }
    inner_attr(g, file_begin(g, q)?, "unstable")
}
/// The first token of the file that has the one at `q`.
pub fn file_begin(g: &G, q: u32) -> Option<u32> {
    let mut c = g.cut(q)?;
    while c.s > c.file.s {
        c = g.cut(c.base - 1).filter(|b| b.base < c.base && std::ptr::eq(b.file, c.file))?;
    }
    Some(c.base)
}
/// `#![name(..)]` of the file that begins at `q`.
pub fn inner_attr(g: &G, mut q: u32, name: &str) -> Option<(u32, u32)> {
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2).kind() == k::LB {
        let end = q + 2 + g.tok(q + 2).payload();
        if g.tok(q + 3).kind() == k::IDENT && g.name(g.tok(q + 3).payload()) == name {
            return Some((q + 3, end));
        }
        q = end + 1;
    }
    None
}
/// Where the variant `name` of the enum whose name is at `q` is.
fn variant_at(g: &G, mut q: u32, name: u32) -> Option<u32> {
    while g.tok(q).kind() != k::LC {
        q += 1;
    }
    let end = q + g.tok(q).payload();
    q += 1;
    while q < end {
        let t = g.tok(q);
        if t == tok(k::IDENT, name) && matches!(g.tok(q - 1).kind(), k::LC | k::COMMA | k::RB) {
            return Some(q);
        }
        q += if opens(t) { t.payload() } else { 0 } + 1;
    }
    None
}
/// Does the library say `#[unstable(..)]` of trait `tr`?
#[cold]
pub fn is_marked_unstable(g: &G, tr: TraitId) -> bool {
    mark(g, mkdef(d::TRAIT, tr.bits())).is_some()
}
/// Does item `x` of a library need a feature that the crate of token `p` does not have?
#[cold]
#[inline(never)]
pub fn unstable_item(g: &G, x: Def, p: u32) -> bool {
    lacks(g, p, mark(g, x))
}
/// Did the text of this crate write the token at `q`, not a macro of a library? Those may use what they like.
#[cold]
pub fn by_hand(g: &G, q: u32) -> bool {
    if crate::inside() || g.core.peek().is_open() || !g.own(q) {
        return false;
    }
    let mut w = q;
    while w >= crate::load::X0 {
        // A crate of macros has no text here. Its macros may have been given features by `allow_internal_unstable`, as
        // `proc_macro::quote!` has, which is one of the library. What it says is from the call itself is noted as the
        // first token there, and differs from it.
        let is_of_program = match g.origin(w) {
            crate::side::Origin::Body(c) => g.body_of(c).open == 0,
            crate::side::Origin::Place(from) => g.tok(from) != g.tok(w),
        };
        if is_of_program {
            return false;
        }
        w = g.writer(w);
    }
    g.mine(w) && !crate::mac::in_prelude(w)
}
/// The feature that the attribute at `at` names.
fn feature_at(g: &G, at: (u32, u32)) -> String {
    (at.0..at.1).find(|q| g.tok(*q).kind() == k::STR).map_or(String::new(), |q| {
        String::from_utf8_lossy(&crate::lex::str_bytes(g.lit(g.tok(q).payload()), 0)).into_owned()
    })
}
/// Rejects the use at `q` of `x`, an item of a library, if it needs a feature that this crate does not have.
#[cold]
#[inline(never)]
pub fn stable(g: &G, x: Def, q: u32) {
    // `core::intrinsics` has rules of its own, see `G::gated`.
    if g.intrm.peek().is_some_and(|m| x == m.def()) || !by_hand(g, q) {
        return;
    }
    refuse_at(g, mark(g, x), q);
}
/// May item `x` of a library be used by a path through modules that are unstable?
#[cold]
pub fn through(g: &G, x: Def) -> bool {
    def_at(g, x).is_some_and(|q| item_attr(g, q, "rustc_allowed_through_unstable_modules").is_some())
}
/// The fns of trait `tr` of a library of which each impl must have one, by `rustc_must_implement_one_of(a, b)`.
#[cold]
pub fn one_of(g: &G, tr: TraitId) -> Option<Vec<u32>> {
    let (a, end) = item_attr(g, def_at(g, mkdef(d::TRAIT, tr.bits()))?, "rustc_must_implement_one_of")?;
    Some(
        (a + 2..end - 1)
            .filter(|q| g.tok(*q).kind() == k::IDENT)
            .map(|q| g.tok(q).payload())
            .collect(),
    )
}
/// Has fn or constant `x` of a trait of a library a body that only those have who ask for a feature?
#[cold]
pub fn bodiless(g: &G, x: Def, q: u32) -> bool {
    g.staged.peek() > g.old.modules
        && older(g, x)
        && by_hand(g, q)
        && lacks(g, q, def_at(g, x).and_then(|at| item_attr(g, at, "rustc_default_body_unstable")))
}
/// Rejects the use at `q` of what has the attribute `unstable` at `at`, unless this crate has the feature.
#[cold]
pub fn refuse_at(g: &G, at: Option<(u32, u32)>, q: u32) {
    if let Some(a) = at {
        if lacks(g, q, at) {
            fail(q, format!("use of unstable library feature `{}`", feature_at(g, a)));
        }
    }
}
impl G {
    /// Tells of a fn of a library that `code` names though it needs a feature which the crate lacks. `place` leads from
    /// what the code has to the text.
    /// The same for what is deprecated, which is a lint.
    pub fn unstable_callee(&self, code: &derust_body::code::Code, place: impl Fn(u32) -> u32) {
        use derust_body::code::{Callee, Op};
        // Which of the callees, if any: hardly a body has one.
        let is_unstable = |callee: &Callee| match callee {
            Callee::Fn { id, .. } => match self.fn_row(*id) {
                crate::door::FnRow::Fn(f) => older(self, f.def()) && self.needs_feature(f) || self.is_deprecated(f),
                _ => false,
            },
            _ => false,
        };
        if !code.callees.iter().any(is_unstable) {
            return;
        }
        for (inst, at) in code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at)).filter(|(inst, _)| inst.op == Op::Call) {
            let callee = &code.callees[inst.b as usize];
            let Callee::Fn { id, .. } = callee else { continue };
            let crate::door::FnRow::Fn(f) = self.fn_row(*id) else { continue };
            let at = place(*at);
            // Not what `?` and the like call by themselves: the name of the fn has to be there.
            let name = tok(k::IDENT, self.fns[f].name);
            let is_path = |q: &u32| matches!(self.tok(*q).kind(), k::IDENT | k::PATH | k::KW | k::LT | k::GT);
            let named = (at..).take_while(is_path).find(|q| self.tok(*q) == name);
            if let Some(at) = named.filter(|_| is_unstable(callee)) {
                if older(self, f.def()) {
                    stable(self, f.def(), at)
                }
                if let Some(note) = crate::fx::advice::old_note(self, f.def(), at) {
                    let kind = crate::wording::kind_of_fn(&self.fns[f]);
                    let msg = format!("use of deprecated {kind} `{}`{note}", self.told_path_of_fn(f));
                    self.lint.note(self, at, crate::lint::l::deprecated, msg)
                }
            }
        }
    }
}
/// Does the crate of token `p` lack the feature that the attribute `unstable` at `at` names?
fn lacks(g: &G, p: u32, at: Option<(u32, u32)>) -> bool {
    let (own, a) = (g.own(p), crate::image::away());
    // What a macro makes has numbers of this run.
    let c = if let Some(a) = a {
        g.crates.iter().find(|c| c.root == a).unwrap_or_else(|| g.crate_at(p))
    } else {
        g.crate_at(p)
    };
    if !own && c.feats.has(Feature::StagedApi) {
        return false;
    }
    let Some((q, end)) = at else { return false };
    let on = |x: u32| {
        let n = crate::lex::str_bytes(g.lit(g.tok(x + 2).payload()), 0);
        if own {
            g.mac.named.lock().unwrap().iter().any(|f| g.name(*f).as_bytes() == n)
        } else {
            c.named.lines().any(|f| f.as_bytes() == n)
        }
    };
    let mut l = (q + 2..end)
        .filter(|x| {
            g.tok(*x).kind() == k::IDENT
                && matches!(g.name(g.tok(*x).payload()), "feature" | "implied_by")
                && g.tok(*x + 2).kind() == k::STR
        })
        .peekable();
    l.peek().is_some() && !l.any(on)
}
/// The text token that names the feature in the attribute `unstable` at `at`.
pub fn feature_named(g: &G, (q, end): (u32, u32)) -> Option<u32> {
    let is_feature = |x: &u32| {
        g.tok(*x).kind() == k::IDENT && g.name(g.tok(*x).payload()) == "feature" && g.tok(*x + 2).kind() == k::STR
    };
    (q + 2..end).find(is_feature).map(|x| g.tok(x + 2))
}
/// Where attribute `name` of fn `f` is, and its end.
#[cold]
pub fn fn_attr(g: &G, f: FnId, name: &str) -> Option<(u32, u32)> {
    item_attr(g, g.fn_word(&g.fns[f])?, name)
}
/// The same for the item whose keyword is at `q`.
#[cold]
pub fn item_attr(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |a| g.tok(a).kind() == k::IDENT && g.name(g.tok(a).payload()) == name)
}
/// The same for a path that ends in `name`, as `::core::prelude::v1::derive`.
pub fn item_attr_path(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |mut a| {
        while g.tok(a) == k::PATH || g.tok(a + 1) == k::PATH {
            a += 1;
        }
        g.tok(a).kind() == k::IDENT && g.name(g.tok(a).payload()) == name
    })
}
/// The attribute of the item at `q` for whose first token `is` holds, and its end.
fn find_attr(g: &G, q: u32, is: impl Fn(u32) -> bool) -> Option<(u32, u32)> {
    let head = |t: u32| {
        t.kind() == k::STR
            || t.kind() == k::KW && matches!(t.payload(), s::EXTERN | s::UNSAFE | s::CONST | s::ASYNC | s::PUB)
    };
    let mut before = g.back(q);
    while before.step_if(head) || before.restricted_pub() {}
    std::iter::from_fn(|| before.attribute())
        .map(|(open, end)| (open + 1, end))
        .find(|a| is(a.0))
}
