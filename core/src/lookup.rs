//! What a name means in a module, and from where it is visible; globs, preludes, editions, and which crate is which.
use crate::{glob::*, lex::*, util::*};
use std::sync::atomic::Ordering::*;

/// In place of a definition: an import that is not resolved yet could change the answer.
pub const UNSURE: Def = Def::of_bits(NONE);
pub fn edition_ix(e: &str) -> usize {
    match e {
        "2015" => 0,
        "2018" => 1,
        "2021" => 2,
        _ => 3,
    }
}
pub fn prim(sym: u32) -> Def {
    match sym {
        s::BOOL => t::BOOL.def(),
        s::TCHAR => t::CHAR.def(),
        s::TSTR => t::STR.def(),
        s::F32..=s::F128 => t::F32.nth(sym - s::F32).def(),
        s::I128..=s::U128 => t::I128.nth(sym - s::I128).def(),
        s::COPY => mkdef(d::TRAIT, COPY.bits()),
        s::CLONE => mkdef(d::TRAIT, CLONE.bits()),
        s::FNONCE => mkdef(d::TRAIT, FNONCE.bits()),
        s::FNMUT => mkdef(d::TRAIT, FNMUT.bits()),
        s::TFN => mkdef(d::TRAIT, FN.bits()),
        s::TDROP => mkdef(d::TRAIT, DROP.bits()),
        _ => Def::NONE,
    }
}

impl G {
    /// Patterns must look `sym` up from now on. Racing workers write the same.
    #[inline]
    pub fn mark(&self, sym: u32, bit: u8) {
        self.patsym.row(sym as usize).mark(bit);
    }
    /// Its bits in `G::patsym`.
    #[inline]
    pub fn marks_of(&self, sym: u32) -> u8 {
        self.patsym.row(sym as usize).peek()
    }
    pub fn unmark(&self, sym: u32, bit: u8) {
        self.patsym.row(sym as usize).unmark(bit);
    }
    /// The type under which the inherent items of `t`, which only core has if it is not nominal, are entered.
    pub fn owner(&self, t: Ty) -> Ty {
        if mods(t) != 0 {
            return if self.deref(t).0 == CPTR {
                t::PARAM0
            } else {
                Ty::param(1)
            };
        }
        match self.tys[t] {
            Tk::App(a, ..) => self.adts[a].ty,
            Tk::Dyn(d, _, _) => self.dyn_owner(d),
            Tk::Slice(_) => t::NEVER,
            Tk::Array(..) => t::UNIT,
            _ => t,
        }
    }
    /// Is this the crate `std` of the real library, whose image is made and has all that is below it?
    pub fn all_of_std(&self) -> bool {
        self.old.making && self.crates.len() > 1 && self.crates.last().is_some_and(|c| c.name == "std")
    }
    /// Is all that this crate stands on library?
    pub fn only_std(&self) -> bool {
        self.crates[..self.crates.len() - 1].iter().all(|c| self.in_lib(c.root))
    }
    /// Does name `s` of the library, which occurs here, lead to what needs drop? Not without that of a module which has
    /// it, and of a root, see `names_that_drop`; another crate may have done that part.
    pub fn leads(&self, s: u32) -> bool {
        let l = &self.old.leads;
        let l = &l[l.partition_point(|x| x.0 < s)..l.partition_point(|x| x.0 <= s)];
        l.is_empty()
            || !self.only_std()
            || (self.syms.occurs("std") || self.syms.occurs("core") || self.allocs.load(Relaxed))
                && l.iter().any(|x| self.syms.occurs(self.name(x.1)))
    }
    /// The fn `core::m::name`.
    pub fn core_fn_at(&self, m: &str, name: &str) -> Option<FnId> {
        self.core_item(&[m], name)
    }
    /// The fn of core with this name in the module that `path` leads to.
    pub fn core_item(&self, path: &[&str], name: &str) -> Option<FnId> {
        let mut module = self.core.peek().first;
        for step in path {
            let next = self.names.get(module, self.syms.find(step)?).ty;
            module = (dk(next) == d::MOD).then(|| ModId::of(next))?;
        }
        let f = self.names.get(module, self.syms.find(name)?).val;
        (dk(f) == d::FN).then(|| FnId::of(f))
    }
    pub fn is_visible(&self, vis: ModId, mut from: ModId) -> bool {
        while from != vis {
            if from == ModId::TOP {
                return false;
            }
            from = self.modules[from].parent;
        }
        true
    }
    /// The same for a module in the crate, as fast as it gets.
    #[inline]
    pub fn sees(&self, vis: ModId, from: ModId) -> bool {
        self.open(vis) || vis == from || self.is_visible(vis, from)
    }
    /// Can module `from` see what has `vis`, without a look at more than that, and is its type no secret either?
    #[inline]
    pub fn sees_all(&self, vis: Vis, from: ModId) -> bool {
        !vis.leaks() && (self.open(vis.module()) || vis.module() == from)
    }
    /// Is what is visible in `vis` so in the whole crate?
    #[inline]
    pub fn open(&self, vis: ModId) -> bool {
        vis == ModId::TOP || vis == self.root.peek()
    }
    /// The smaller of two areas in which something is visible, of which one is in the other.
    pub fn narrower(&self, a: ModId, b: ModId) -> ModId {
        if self.is_visible(a, b) {
            b
        } else {
            a
        }
    }
    /// A struct or enum in the (global) type `t` that is not visible in all of the area `from`.
    pub fn hidden(&self, t: Ty, from: ModId) -> Option<&Adt> {
        if t == Ty::NONE || t.is_local() || !self.nature(t.base()).has_any(Nature::HIDDEN) {
            return None;
        }
        let list = |a: List| self.list(a).iter().find_map(|t| self.hidden(*t, from));
        let adt = |a: AdtId| Some(&self.adts[a]).filter(|a| !self.open(a.vis) && !self.is_visible(a.vis, from));
        match self.kind(t) {
            Tk::Struct(a) | Tk::Enum(a) => adt(a),
            Tk::App(a, s) => adt(a).or_else(|| list(s)),
            Tk::Tuple(s) => list(s),
            Tk::Array(e, _)
            | Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::Proj(_, e)
            | Tk::FnDef(_, e)
            | Tk::Closure(_, e)
            | Tk::Dyn(_, e, _) => self.hidden(e, from),
            _ => None,
        }
    }
    /// `v`, or the smallest area of a struct or enum in `t`.
    fn area(&self, t: Ty, mut v: ModId) -> ModId {
        while let Some(a) = self.hidden(t, v) {
            v = a.vis;
        }
        v
    }
    /// A struct or enum of this crate in the (global) type `t` that is not `pub`.
    fn not_pub(&self, t: Ty) -> Option<&Adt> {
        if t == Ty::NONE || t.is_local() || t.base().is_prim() {
            return None;
        }
        let list = |a: List| self.list(a).iter().find_map(|t| self.not_pub(*t));
        let adt = |a: AdtId| Some(&self.adts[a]).filter(|x| a >= self.base.adts && x.vis != ModId::TOP);
        match self.kind(t) {
            Tk::Struct(a) | Tk::Enum(a) => adt(a),
            Tk::App(a, s) => adt(a).or_else(|| list(s)),
            Tk::Tuple(s) => list(s),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.not_pub(e),
            _ => None,
        }
    }
    /// A trait of this crate that is not public and of which `t` names an associated type.
    #[cold]
    fn private_proj(&self, t: Ty) -> Option<&Trait> {
        if t == Ty::NONE || t.is_local() || !self.hasj(t) {
            return None;
        }
        let list = |a: List| self.list(a).iter().find_map(|t| self.private_proj(*t));
        match self.kind(t) {
            Tk::Proj(i, e) => {
                let own = self.atys[i].of.peek().as_trait().filter(|tr| *tr >= self.base.traits);
                let private = own.map(|tr| &self.traits[tr]);
                let private = private.filter(|t| self.names.get(t.module, t.name).tvis != ModId::TOP);
                if private.is_some() {
                    private
                } else {
                    self.private_proj(e)
                }
            }
            Tk::App(_, s) | Tk::Tuple(s) => list(s),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.private_proj(e),
            _ => None,
        }
    }
    /// `v`, or the smallest area of a trait that an object in `t` is of.
    #[cold]
    fn dyn_area(&self, t: Ty, v: ModId) -> ModId {
        if t == Ty::NONE || t.is_local() || t.base().is_prim() {
            return v;
        }
        let list = |a: List| self.list(a).iter().fold(v, |v, t| self.dyn_area(*t, v));
        match self.kind(t) {
            Tk::App(_, s) | Tk::Tuple(s) => list(s),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.dyn_area(e, v),
            Tk::Dyn(..) => self.dyn_bounds(t.base()).iter().filter(|b| b.tr.is_trait()).fold(v, |v, b| {
                let t = &self.traits[b.tr.expect_trait()];
                self.narrower(v, self.names.get(t.module, t.name).tvis)
            }),
            _ => v,
        }
    }
    /// Rejects associated types of an impl that are visible in fewer places than the trait and the types it is for.
    pub fn check_area(&self, tr: TraitId, args: Ty, ty: Ty, tk: u32) {
        let t = &self.traits[tr];
        if let Some(a) = self.not_pub(ty) {
            if self.names.get(t.module, t.name).tvis == ModId::TOP
                && self
                    .trargs(tr, &args)
                    .iter()
                    .all(|t| self.not_pub(*t).is_none() && self.dyn_area(*t, ModId::TOP) == ModId::TOP)
            {
                fail(tk, format!("private type `{}` in public interface", self.name(a.name)));
            }
        }
        if self.hasj(ty) {
            if let Some(x) = self.private_proj(ty) {
                if self.names.get(t.module, t.name).tvis == ModId::TOP
                    && self
                        .trargs(tr, &args)
                        .iter()
                        .all(|t| self.not_pub(*t).is_none() && self.private_proj(*t).is_none())
                {
                    fail(tk, format!("private trait `{}` in public interface", self.name(x.name)));
                }
            }
        }
        if !self.nature(ty.base()).has_any(Nature::HIDDEN) {
            return;
        }
        let v = self.trargs(tr, &args).iter().fold(
            if tr < NBT {
                ModId::TOP
            } else {
                self.names.get(t.module, t.name).tvis
            },
            |v, t| self.area(*t, v),
        );
        if let Some(a) = self.hidden(ty, v) {
            let v = self.trargs(tr, &args).iter().fold(v, |v, t| self.dyn_area(*t, v));
            if self.hidden(ty, v).is_some() {
                fail(tk, format!("private type `{}` in public interface", self.name(a.name)));
            }
        }
    }
    /// Looks `sym` up in module `m`. `ns` 0 = types, 1 = values. Explicit names, then globs.
    #[inline]
    pub fn lookup(&self, m: ModId, sym: u32, ns: usize) -> Def {
        let e = self.names.get(m, sym);
        let r = if ns == 0 { e.ty } else { e.val };
        if r.is_some() && dk(r) != d::IMPORT {
            return r;
        }
        if self.modules[m].globs != 0 {
            return self.lookup_globs::<false, false>(m, sym, ns, m).0;
        }
        Def::NONE
    }
    /// Do the globs of module `m` give different things for `sym`, which it does not define itself?
    // Not within `ty_unsized`, which each type goes through: few names come from globs.
    #[inline(never)]
    pub fn clash(&self, m: ModId, sym: u32, ns: usize) -> bool {
        let e = self.names.get(m, sym);
        (if ns == 0 { e.ty } else { e.val }).is_none() && self.clash_of(m, sym, ns) && !self.lets_clash(m)
    }
    /// Does a supertrait of `tr` name an associated type? `S: Send2<B>, B: Body` with `trait Send2<B: Body>:
    /// Up<B::Data>`.
    pub fn names_types(&self, tr: Asks, depth: u32) -> bool {
        let Some(tr) = tr.as_trait() else { return false };
        let t = &self.traits[tr];
        t.np > 1
            && depth < 8
            && self
                .bounds
                .slice(t.b0, t.na as usize)
                .iter()
                .any(|s| self.hasj(s.args) || self.names_types(s.tr, depth + 1))
    }
    /// Does a name that is visible within `v` come to `m` through a glob in `cur`? That takes only what `cur` sees
    /// itself.
    #[inline]
    fn through_glob(&self, v: ModId, cur: ModId, m: ModId) -> bool {
        self.is_visible(v, m) && (cur == m || self.is_visible(v, cur))
    }
    /// In a module of another crate that is but a lint.
    #[cold]
    fn lets_clash(&self, m: ModId) -> bool {
        m < self.root.peek() && self.syms.find("ambiguous_glob_imports").is_some_and(|n| self.allows(n))
    }
    /// The same, whatever the module itself has under the name.
    pub fn clash_of(&self, m: ModId, sym: u32, ns: usize) -> bool {
        let own = |of: Owner| {
            let e = self.names.get(of, sym);
            if ns == 0 && !of.is_type() {
                (e.ty, e.tvis)
            } else {
                (e.val, e.vvis)
            }
        };
        // Mostly there is one: `use super::*`.
        let one = self.globs[self.modules[m].globs as usize - 1];
        if one.next == 0 && dk(one.target) == d::MOD && own(ModId::of(one.target).into()).0.is_some() {
            return false;
        }
        let (mut seen, mut i, mut found) = (vec![m], 0, Def::NONE);
        while i < seen.len() {
            let cur = seen[i];
            i += 1;
            let mut gl = self.modules[cur].globs;
            while gl != 0 {
                let gb = self.globs[gl as usize - 1];
                gl = gb.next;
                if cur != m && !self.is_visible(gb.vis, m) {
                    continue;
                }
                let module = (dk(gb.target) == d::MOD).then(|| ModId::of(gb.target));
                let (r, v) = own(module.map_or_else(|| Owner::of_type(gb.target.ty()), Owner::from));
                if r.is_some()
                    && if module.is_some() {
                        self.through_glob(v, cur, m)
                    } else {
                        dk(r) == d::VARIANT
                    }
                {
                    if found.is_some() && found != r {
                        return true;
                    }
                    found = r;
                }
                // A name of its own hides what comes from globs there, seen or not.
                else if let Some(t) = module {
                    if r.is_none() && self.modules[t].globs != 0 && !seen.contains(&t) {
                        seen.push(t);
                    }
                }
            }
        }
        false
    }
    /// Trait `tr` comes to module `m` through globs. Is it only by its name, which another trait has there because its
    /// glob is the first?
    #[inline(never)]
    pub fn outrun(&self, m: ModId, tr: TraitId) -> bool {
        let one = self.globs[self.modules[m].globs as usize - 1];
        // Mostly there is one: `use super::*`.
        if one.next == 0
            && dk(one.target) == d::MOD
            && self.names.get(ModId::of(one.target), SCOPE | tr.bits()).ty.is_some()
        {
            return false;
        }
        let r = self.first_glob(m, self.traits[tr].name);
        dk(r) == d::TRAIT && r != mkdef(d::TRAIT, tr.bits()) && !self.renamed_glob(m, tr, &mut vec![])
    }
    /// The globs of module `m`, in the order written.
    pub fn globs_of(&self, m: ModId) -> Vec<Def> {
        let (mut l, mut gl) = (vec![], self.modules[m].globs);
        while gl != 0 {
            let gb = self.globs[gl as usize - 1];
            gl = gb.next;
            l.push(gb.target);
        }
        l.reverse();
        l
    }
    /// The trait `sym` of those that module `m` has only from globs: the first of them counts, if all are defined where
    /// the globs point, or if there is but one. Nothing if that is not known: names that such a module imports itself
    /// arrive before these, in the order of the steps in which rustc resolves imports.
    fn first_glob(&self, m: ModId, sym: u32) -> Def {
        let (mut first, mut late, mut from) = (Def::NONE, true, vec![]);
        for x in self.globs_of(m) {
            if dk(x) != d::MOD {
                if self.names.get(Owner::of_type(x.ty()), sym).val.is_some() {
                    return Def::NONE;
                }
                continue;
            }
            let t = ModId::of(x);
            let (r, v) = self.lookup_vis(t, sym, 0, m);
            if r.is_none() || !self.is_visible(v, m) {
                continue;
            }
            if dk(r) != d::TRAIT {
                return Def::NONE;
            }
            if first.is_none() {
                first = r;
            }
            // All names of another crate are known from the start.
            late &= t < self.root.peek() || self.traits[TraitId::of(r)].module == t;
            from.push(t);
        }
        if from.len() > 1 && !late {
            return Def::NONE;
        }
        if from.len() == 1 && from[0] >= self.root.peek() && self.names.get(from[0], sym).ty.is_none() {
            return self.first_glob(from[0], sym);
        }
        first
    }
    /// Does trait `tr` come through the globs of module `m` under another name than its own?
    fn renamed_glob(&self, m: ModId, tr: TraitId, seen: &mut Vec<ModId>) -> bool {
        if seen.contains(&m) || self.modules[m].globs == 0 {
            return false;
        }
        seen.push(m);
        self.globs_of(m).into_iter().any(|x| {
            dk(x) == d::MOD
                && (self.names.get(ModId::of(x), SCOPE | tr.bits()).val.is_some()
                    || self.renamed_glob(ModId::of(x), tr, seen))
        })
    }
    /// What `sym` is in module `m`, and where that is visible, seen from module `from`: a name that arrives in several
    /// ways counts as visible if one of them is.
    pub fn lookup_vis(&self, m: ModId, sym: u32, ns: usize, from: ModId) -> (Def, ModId) {
        let e = self.names.get(m, sym);
        let r = if ns == 0 { (e.ty, e.tvis) } else { (e.val, e.vvis) };
        if r.0.is_some() && dk(r.0) != d::IMPORT {
            return r;
        }
        if self.modules[m].globs != 0 {
            return self.lookup_globs::<false, true>(m, sym, ns, from);
        }
        (Def::NONE, ModId::TOP)
    }
    /// `STRICT`: `UNSURE` if an import that is not resolved yet could change the answer.
    /// `VIS`: also says where the name is visible, for `from`.
    #[inline(never)]
    pub fn lookup_globs<const STRICT: bool, const VIS: bool>(
        &self,
        m: ModId,
        sym: u32,
        ns: usize,
        from: ModId,
    ) -> (Def, ModId) {
        let mut open = self.modules[m].open != 0;
        let (mut seen, mut area) = (Few::new(), Few::new());
        seen.push(m);
        // Per module in `seen`: where names that came through it so far are visible.
        area.fill((0..VIS as u32).map(|_| ModId::TOP));
        let mut i = 0;
        let (mut found, mut fvis) = (Def::NONE, ModId::TOP);
        // Breadth-first over the glob graph; every hop must be visible from the module that globs.
        while i < seen.len() {
            let cur = seen[i];
            let cv = if VIS { area[i] } else { ModId::TOP };
            i += 1;
            let mut gl = self.modules[cur].globs;
            while gl != 0 {
                let gb = self.globs[gl as usize - 1];
                gl = gb.next;
                if cur != m && !self.is_visible(gb.vis, m) {
                    continue;
                }
                let gv = if VIS { self.narrower(cv, gb.vis) } else { ModId::TOP };
                // `use Trait::*` would bring its fns, with a feature that is missing here.
                if dk(gb.target) == d::TRAIT {
                    continue;
                }
                let (own, tm) = if dk(gb.target) == d::MOD {
                    (ModId::of(gb.target).into(), Some(ModId::of(gb.target)))
                } else {
                    (Owner::of_type(gb.target.ty()), None)
                };
                let e = self.names.get(own, sym);
                // Variants are also types.
                let (r, v) = if ns == 0 && tm.is_some() {
                    (e.ty, e.tvis)
                } else {
                    (e.val, e.vvis)
                };
                if r.is_some()
                    && dk(r) != d::IMPORT
                    && (tm.is_none() && dk(r) == d::VARIANT && !(ns == 1 && self.no_value(r, m))
                        || tm.is_some() && self.through_glob(v, cur, m))
                {
                    // The list is the wrong way round, and the first counts where a clash is but a lint.
                    if !VIS {
                        found = r;
                        continue;
                    }
                    let v = self.narrower(
                        gv,
                        if tm.is_none() {
                            self.adt(gb.target.ty()).unwrap().vis
                        } else {
                            v
                        },
                    );
                    if found.is_none() {
                        (found, fvis) = (r, v);
                    } else if self.is_visible(v, fvis) {
                        (found, fvis) = (r, v);
                    }
                }
                // A name of its own hides what comes from globs there, seen or not.
                else if let Some(tm) = tm.filter(|_| r.is_none() || dk(r) == d::IMPORT) {
                    if STRICT {
                        open |= r.is_some() && dk(r) == d::IMPORT || self.modules[tm].open != 0;
                    }
                    // Nothing arrives through a module without globs but its own names.
                    if self.modules[tm].globs == 0 {
                        continue;
                    }
                    if !VIS {
                        if !seen.contains(&tm) {
                            seen.push(tm);
                        }
                    } else if !seen.iter().zip(area.iter()).any(|(s, a)| *s == tm && self.is_visible(*a, gv)) {
                        seen.push(tm);
                        area.push(gv);
                    }
                }
            }
            if found.is_some() && (!VIS || self.sees(fvis, from)) {
                return (found, fvis);
            }
            if STRICT && open {
                return (UNSURE, ModId::TOP);
            }
        }
        (found, fvis)
    }
    /// Is struct or variant `x` nothing in the namespace of values, seen from module `from`: with braces, or
    /// `#[non_exhaustive]` in another crate?
    pub fn no_value(&self, x: Def, from: ModId) -> bool {
        let (a, kind, open) = if dk(x) == d::VARIANT {
            let v = &self.variants[VariantId::of(x)];
            (v.adt, v.kind, v.open)
        } else {
            let a = &self.adts[AdtId::of(x)];
            (AdtId::of(x), a.kind, a.der & crate::attr::OPEN != 0)
        };
        kind == Form::Named || open && self.crate_of(self.adts[a].module) != self.crate_of(from)
    }
    /// Next path segment inside `d`, for module `from`: nothing if it is not visible there.
    pub fn member(&self, x: Def, sym: u32, ns: usize, from: ModId) -> Def {
        match dk(x) {
            d::MOD => {
                let (r, v) = self.lookup_vis(ModId::of(x), sym, ns, from);
                if self.sees(v, from) {
                    r
                } else {
                    Def::NONE
                }
            }
            d::TYPE => self.names.get(Owner::of_type(x.ty()), sym).val,
            _ => Def::NONE,
        }
    }
    /// `lookup` in module `m`, and if that is a block, then in what is around it.
    #[inline]
    pub fn lexical(&self, mut m: ModId, sym: u32, ns: usize) -> Def {
        loop {
            let r = self.lookup(m, sym, ns);
            if r.is_some() || !self.modules[m].block {
                return r;
            }
            m = self.modules[m].parent;
        }
    }
    /// The module that `self` is in `m`: itself, unless it is a block.
    #[inline]
    pub fn real(&self, mut m: ModId) -> ModId {
        while self.modules[m].block {
            m = self.modules[m].parent;
        }
        m
    }
    /// `lookup` of a name that is not qualified: the prelude comes last.
    #[inline]
    pub fn scoped(&self, m: ModId, sym: u32, ns: usize) -> Def {
        let mut r = self.lexical(m, sym, ns);
        if r.is_none() && ns == 0 && self.others.peek() {
            r = self.other_crate(m, sym);
        }
        if r.is_none() {
            self.in_prel(m, sym, ns)
        } else {
            r
        }
    }
    /// The crate `sym` among those that the crate of `m` was given: such a name hides one of the prelude.
    #[cold]
    pub fn other_crate(&self, m: ModId, sym: u32) -> Def {
        self.crate_given(self.crate_of(m), sym)
    }
    /// The crate that the one with this `root` was given as `sym`, and notes that this one is named.
    fn crate_given(&self, root: ModId, sym: u32) -> Def {
        self.is_named(root, self.names.get(root, EXT | sym).ty)
    }
    /// The one with this `root` has found the crate `of` by its name.
    fn is_named(&self, root: ModId, of: Def) -> Def {
        if dk(of) == d::MOD && root == self.root.peek() {
            let module = ModId::of(of);
            let known = self.named_crates.read().unwrap().contains(&module);
            if !known {
                self.named_crates.write().unwrap().insert(module);
            }
        }
        of
    }
    /// Has this crate looked for the one that it was given as `name`?
    pub fn was_named(&self, name: &str) -> bool {
        let id = self.crates.last().unwrap().externs.iter().find(|x| x.0 == name).unwrap().1;
        let root = self.crates.iter().find(|c| c.id == id).unwrap().root;
        self.named_crates.read().unwrap().contains(&root)
    }
    /// What the prelude has for module `m` as `sym`.
    #[inline]
    pub fn in_prel(&self, m: ModId, sym: u32, ns: usize) -> Def {
        if self.prel.peek().is_none() {
            return Def::NONE;
        }
        self.prel_in(m).map_or(Def::NONE, |p| self.lookup(p, sym, ns))
    }
    /// The prelude of module `m`, if it has one.
    #[inline]
    pub fn prel_in(&self, m: ModId) -> Option<ModId> {
        if m >= self.root.peek() {
            if self.feat(Feature::NoImplicitPrelude) && self.bare(m) {
                None
            } else {
                self.prel.peek()
            }
        } else if self.in_core(m) {
            self.prelc[3].peek()
        } else {
            self.prel_of(m)
        }
    }
    #[cold]
    fn prel_of(&self, m: ModId) -> Option<ModId> {
        let r = self.crate_of(m);
        self.crate_with(r).map_or(self.prel.peek(), |c| {
            if c.feats.has(Feature::NoImplicitPrelude) && self.bare(m) {
                None
            } else {
                (if c.feats.has(Feature::NoStd) {
                    &self.prelc
                } else {
                    &self.prels
                })[edition_ix(&c.edition)]
                .peek()
            }
        })
    }
    /// Is module `m` in one with `#![no_implicit_prelude]`?
    #[cold]
    pub fn bare(&self, mut m: ModId) -> bool {
        loop {
            let x = &self.modules[m];
            if x.bare {
                return true;
            }
            if x.parent == ModId::TOP {
                return false;
            }
            m = x.parent;
        }
    }
    /// Does this crate have the feature `n`? Once its attributes are read. The library has all.
    #[cold]
    pub fn feature(&self, n: &str) -> bool {
        crate::inside() || self.mac.named.lock().unwrap().iter().any(|x| self.name(*x) == n)
    }
    /// Has this crate the name `n` in it, say of a feature or a lint? It is not looked at where.
    #[cold]
    pub fn writes(&self, n: &str) -> bool {
        self.syms
            .find(n)
            .is_some_and(|n| self.old.nsym == 0 || self.old.making || n >= self.old.nsym || self.wrote(n))
    }
    /// Is the lint `n` named anywhere but in `deny` and `forbid`?
    #[cold]
    pub fn allows(&self, n: u32) -> bool {
        self.files.own().iter().any(|c| {
            let l: Vec<u32> = self.toks_at(c.base, c.base + c.n).collect();
            (0..l.len()).any(|i| {
                l[i] == tok(k::IDENT, n)
                    && match l[..i].iter().rposition(|t| t.kind() == k::LP) {
                        Some(p) if p != 0 && l[p - 1].kind() == k::IDENT => {
                            !matches!(self.name(l[p - 1].payload()), "deny" | "forbid")
                        }
                        _ => true,
                    }
            })
        })
    }
    pub fn wrote(&self, n: u32) -> bool {
        self.files
            .own()
            .iter()
            .any(|c| self.toks_at(c.base, c.base + c.n).any(|t| t == tok(k::IDENT, n)))
    }
    /// The modules of this crate, the root first.
    pub fn own_modules(&self) -> impl Iterator<Item = ModId> + Clone {
        let root = self.root.peek();
        root.run(self.modules.len() as u32 - root.bits())
    }
    /// Do we have a core?
    #[inline]
    pub fn has_our_core(&self) -> bool {
        self.core.peek().first != ModId::TOP
    }
    /// Is this crate our core itself?
    #[inline]
    pub fn is_core(&self) -> bool {
        self.core.peek().first == self.root.peek()
    }
    /// Is module `m` one of our core?
    #[inline]
    pub fn in_core(&self, m: ModId) -> bool {
        self.core.peek().has(m)
    }
    /// Or of the real alloc or std, or of a crate that they use? Then its code is that of the library, however the
    /// program is made.
    #[inline]
    pub fn in_lib(&self, m: ModId) -> bool {
        m < self.old.modules || self.in_core(m)
    }
    /// May a program not name `sym` of module `m`, or that module itself (`NONE`)? Without its feature
    /// `core::intrinsics` has only what was stable before it.
    #[cold]
    pub fn gated(&self, m: ModId, sym: u32) -> bool {
        Some(m) == self.intrm.peek()
            && (sym == NONE || !matches!(self.name(sym), "transmute" | "copy" | "copy_nonoverlapping" | "write_bytes"))
            && !self.writes("core_intrinsics")
    }
    /// `sym` of module `m`, named at `q`: is it one of those of `core::intrinsics` that were stable before the module
    /// was not? Then a lint says so.
    #[cold]
    pub fn by_accident(&self, m: ModId, sym: u32, q: u32) {
        if Some(m) == self.intrm.peek() && self.own(q) && !self.gated(m, sym) && self.gated(m, NONE) {
            self.lint.note(
                self,
                q,
                crate::lint::l::unstable_imports,
                "use of deprecated import through accidentally stabilized module `intrinsics`".into(),
            );
        }
    }
    /// The module around module `x`; 0 for a root.
    pub fn up(&self, x: Def) -> Def {
        match self.modules[self.real(ModId::of(x))].parent {
            ModId::TOP => Def::NONE,
            p => self.real(p).def(),
        }
    }
    /// First segment of a path (type namespace), handling crate/self/super. What is neither in the module nor primitive
    /// is a crate.
    pub fn first(&self, m: ModId, sym: u32, ns: usize) -> Def {
        match sym {
            s::CRATE => self.crate_of(m).def(),
            s::SELF => self.real(m).def(),
            s::SUPER => self.up(m.def()),
            _ => {
                let r = self.scoped(m, sym, ns);
                if r.is_none() && ns == 0 {
                    self.global(m, sym)
                } else {
                    r
                }
            }
        }
    }
    /// A name that every module of the crate of `m` has: a primitive type or trait, or another crate.
    pub fn global(&self, m: ModId, sym: u32) -> Def {
        match prim(sym) {
            r if r.is_some() && !(dk(r) == d::TRAIT && self.traits[TraitId::of(r)].module != ModId::TOP) => r,
            _ => self.outside(m, sym),
        }
    }
    /// The path of the file with the token `q` as programs see it.
    pub fn shown_path(&self, p: &str, q: u32) -> String {
        for (from, to) in self.crate_at(q).remap.iter().rev() {
            if let Ok(r) = std::path::Path::new(p).strip_prefix(from) {
                return if r.as_os_str().is_empty() {
                    to.clone()
                } else {
                    std::path::Path::new(to).join(r).to_string_lossy().into_owned()
                };
            }
        }
        p.into()
    }
    /// What `extern crate sym` finds in the crate of module `m`.
    pub fn krate(&self, m: ModId, sym: u32) -> Def {
        let root = self.crate_of(m);
        match self.crate_given(root, sym) {
            Def::NONE => self.no_prelude(root, sym).unwrap_or_else(|| self.names.get(ModId::TOP, sym).ty),
            r => r,
        }
    }
    /// The crate `sym` that was given to the one with this `root` as `--extern noprelude:sym`.
    #[cold]
    fn no_prelude(&self, root: ModId, sym: u32) -> Option<Def> {
        let user = self.crate_with(root)?;
        let id = user.externs.iter().find(|x| x.0 == self.name(sym))?.1;
        Some(self.is_named(root, self.crates.iter().find(|c| c.id == id)?.root.def()))
    }
    /// The crate that has the name `sym` in the crate of module `m`: what `::sym` is there.
    #[inline(never)]
    pub fn outside(&self, m: ModId, sym: u32) -> Def {
        match self.crate_given(self.crate_of(m), sym) {
            Def::NONE
                if sym == crate::lex::s::STD
                    && self.unseen.name
                    && !self.std.load(Relaxed)
                    && self.crate_of(m) == self.root.peek() =>
            {
                Def::NONE
            }
            Def::NONE
                if sym == crate::lex::s::ALLOC && !self.alloc.load(Relaxed) && self.crate_of(m) == self.root.peek() =>
            {
                Def::NONE
            }
            Def::NONE => self.names.get(ModId::TOP, sym).ty,
            r => r,
        }
    }
    /// The root of the crate of module `m` if that is of edition 2015.
    #[inline]
    pub fn root15(&self, m: ModId) -> Option<ModId> {
        if self.e15.1 {
            self.root15_(m)
        } else {
            None
        }
    }
    #[cold]
    fn root15_(&self, m: ModId) -> Option<ModId> {
        let r = self.crate_of(m);
        self.crate_with(r).is_some_and(|c| c.edition == "2015").then_some(r)
    }
    /// The root of the crate of module `m` if the path that begins at `q` there is from a macro of edition 2015, and
    /// the crate is not: names are looked up in the root, and then among the crates.
    #[inline]
    pub fn virt15(&self, m: ModId, q: u32) -> Option<ModId> {
        if q >= crate::load::X0 && (self.e15.1 || crate::pm::any_edition()) {
            self.virt15_(m, q)
        } else {
            None
        }
    }
    #[cold]
    fn virt15_(&self, m: ModId, q: u32) -> Option<ModId> {
        let t = self.tok(q);
        (t.kind() == k::IDENT && !crate::mac::dollar(t) && self.root15(m).is_none() && self.edition_of(q) == "2015")
            .then(|| self.crate_of(m))
    }
    /// What `::sym` is in module `m`, in namespace `ns`.
    /// The name is written at `q`.
    pub fn colons(&self, m: ModId, q: u32, sym: u32, ns: usize) -> Def {
        match self
            .root15(m)
            .or_else(|| self.virt15(m, q))
            .map_or(Def::NONE, |r| self.lookup(r, sym, ns))
        {
            Def::NONE if ns == 0 => self.outside(m, sym),
            x => x,
        }
    }
    /// The edition of the crate with the token `q`; that of our core for the macros that are built in.
    #[cold]
    pub fn edition(&self, q: u32) -> &str {
        use crate::{load::X0, mac::PTOKS};
        if q < X0 && q >= X0 - PTOKS as u32 {
            return "2024";
        }
        &self.crate_at(q).edition
    }
    /// Is it the `$crate` of this one?
    pub fn is_root(&self, t: u32) -> bool {
        crate::mac::dollar(t) && self.names.get(ModId::TOP, t.payload()).ty == self.root.peek().def()
    }
    /// The root of the crate that module `m` is in.
    #[inline]
    pub fn crate_of(&self, mut m: ModId) -> ModId {
        let r = self.root.peek();
        if m >= r {
            return r;
        }
        while m != ModId::TOP && self.modules[m].parent != ModId::TOP {
            m = self.modules[m].parent;
        }
        m
    }
    /// Is there a core? Then panics go to its `panic_impl`, and lib/intrins.rs has the parts.
    pub fn has_core(&self) -> bool {
        self.lang[La::UNWSAID as usize].peek() != 0
    }
    /// `name` of module `m` of the real std, if the program stands on that.
    #[cold]
    pub fn real_std(&self, m: &str, name: &str, ns: usize) -> Option<Def> {
        let std = self.names.get(ModId::TOP, crate::lex::s::STD).ty;
        if dk(std) != d::MOD || ModId::of(std) == self.core.peek().first {
            return None;
        }
        let m = self.names.get(ModId::of(std), self.syms.find(m)?).ty;
        if dk(m) != d::MOD {
            return None;
        }
        let x = self.lookup(ModId::of(m), self.syms.find(name)?, ns as _);
        (x.is_some()).then_some(x)
    }
    /// The real core's trait `GlobalAlloc`, and its fn for the `k`th of those that alloc declares, see `attr::connect`.
    #[cold]
    pub fn galloc_fn(&self, k: u32) -> Option<(TraitId, FnId)> {
        let m = self.lookup(self.core.peek().first, self.syms.find("alloc")?, 0);
        let t = if dk(m) == d::MOD {
            self.lookup(ModId::of(m), self.syms.find("GlobalAlloc")?, 0)
        } else {
            Def::NONE
        };
        if dk(t) != d::TRAIT {
            return None;
        }
        let id = TraitId::of(t);
        let (n, tr) = (self.syms.find(["alloc", "dealloc", "realloc", "alloc_zeroed"][k as usize])?, &self.traits[id]);
        Some((id, (tr.f0.run(tr.nf)).find(|&f| self.fns[f].name == n)?))
    }
}
