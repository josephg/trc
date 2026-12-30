//! `impl Trait`: as the type of an argument a parameter without a name, behind all others of the fn. In a result it is
//! an opaque type (`AType`): bodies see only its bounds, which `know` adds to those in scope, and treat its values as
//! those of a parameter. The body of the fn itself has a variable for it (`hide`). What it is comes out when all bodies
//! are checked, so bodies in which one occurs are kept, like generic ones, and compiled after that.
use super::*;

/// The name of a parameter that has none.
pub const NONAME: u32 = u32::MAX;
/// `Fx::impls`: where `impl Trait` may stand.
pub const ARG: u8 = 1;
pub const RET: u8 = 2;
/// In the result of a fn of a trait.
pub const TRET: u8 = 3;
/// In `Fx::impls`: there was one.
pub const MET: u8 = 16;
/// In `Fx::impls`: within another one.
const NEST: u8 = 4;
/// In `Fx::impls`: this one has `use<..>`.
const USES: u8 = 32;
/// See `Fx::uncover`.
/// It is not known yet what an opaque type is.
pub const LATER: &str = "cannot resolve opaque type";
/// A body has told what its opaque types are, but has to be read again when that is known of the fns that it calls:
/// `G::put_off`.
pub const AGAIN: &str = "unsupported: fns whose results are opaque types without a size that call each other";
const OWN: &str = "unsupported: the value of an opaque type where the fn that defines it knows what it is";
/// In `Fx::impls`: this one has `?Sized`.
const UNSIZED: u8 = 8;

/// In `Fx::impls`, with `RET`: in what an alias or an associated type of an impl stands for. `Fx::al` tells which.
pub const ALI: u8 = 64;
/// Fails if what an opaque type of an alias is does not meet its bounds with nothing but what the alias, or the impl,
/// says of its parameters.
#[cold]
pub fn check(g: &G, fx: &mut Fx) {
    for &(f, name) in g.uses.lock().unwrap().iter() {
        lifetimes(g, &g.fns[f], name);
    }
    for it in g.own_atys() {
        let x = g.atys[it].clone();
        let Some(hidden) = x.hid.get().filter(|_| x.of.peek().is_opaque()) else {
            continue;
        };
        if x.stands == StandsBits::ALIAS && x.alias.is_none() && !g.hasp(hidden) {
            continue;
        }
        let (b0, nb) = match x.stands.get() {
            Stands::Alias => (x.w0, x.nw),
            Stands::Impl(im) => (g.timpls[im].b0, g.timpls[im].nb),
            _ => continue,
        };
        fx.enter_wf(b0, nb, None, x.tok);
        // rustc tells it where the fn gives the value, if a fn does.
        let place = match x.of.peek().as_fn().map(|f| g.fns[f].body()) {
            Some(body) if body != 0 => last_value(g, body),
            _ => x.tok,
        };
        let id: Vec<Ty> = (0..t::params()).map(|i| Ty::param(i)).collect();
        // Of a closure: what the fn that it is in asks for. It is checked there that it meets the bounds.
        let mut l = vec![];
        g.closures_in(hidden, &mut l);
        for (c, a) in &l {
            let Some(f) = g.clos[*c].within.peek().as_fn() else {
                continue;
            };
            let f = g.fns[f];
            let mut asked: Vec<(Asks, Ty)> =
                g.bounds.slice(f.b0, f.nb as usize).iter().map(|b| (b.tr, b.args)).collect();
            if let Some(tr) = f.of_trait() {
                asked.push((tr.into(), fx.identity(tr)));
            }
            for (tr, args) in asked {
                let args = fx.nz(g.subst(args, g.tuple_of(*a)));
                fx.demand(tr, args, g.clos[*c].tok);
            }
        }
        if !l.is_empty() {
            fx.finish();
            continue;
        }
        for b in g.bounds.slice(x.b0, x.nb as usize) {
            let old = crate::glob::show(true);
            let a = guard(|| g.subst(b.args, &id));
            crate::glob::show(old);
            let Ok(a) = a else { continue };
            let a = fx.nz(a);
            fx.demand(b.tr, a, place);
        }
        fx.finish();
    }
}
/// Does fn `f` define the opaque type of an alias?
pub fn defines(g: &G, f: FnId) -> bool {
    let mut last = g.fns[f].opaques.get();
    while let Some(it) = last {
        let x = &g.atys[it];
        if matches!(x.stands.get(), Stands::Defines(_)) {
            return true;
        }
        last = x.before();
    }
    false
}
/// Fails if fn `f`, which defines the opaque type of the alias with the name `name`, gives it a lifetime that is not
/// one of its own parameters, or one of these twice. Only what the text shows: what else is the same or `'static` is
/// not known without a borrow checker.
#[cold]
fn lifetimes(g: &G, f: &Func, name: u32) {
    let after = |q: u32| q + 1 + g.tok(q).payload();
    let is_life = |q: u32| g.tok(q).kind() == k::LIFE;
    let mut bound: Vec<u32> = vec![]; // by a `for<..>`
    let mut within = 0; // the end of the last `Fn(..) -> ..`, where `'_` is one of its own
                        // Where what the fn returns begins.
    let mut q = f.sig;
    if g.tok(q) == k::LT {
        q = g.skip_angles(q);
    }
    let ret = after(q);
    // What it returns is told at the end of the body, as there it is defined.
    let place = |q: u32| if q > ret { last_value(g, f.body()) } else { q };
    let mut q = f.sig;
    while q < f.body() {
        let t = g.tok(q);
        // `x: impl Fn(A<'_>)` has a parameter of its own there, and defines nothing.
        if t == kw(s::IMPL) && q < ret {
            q = type_end(g, q + 1, f.body());
            continue;
        }
        if t == kw(s::FOR) && g.tok(q + 1) == k::LT {
            bound.extend(
                (q + 2..g.skip_angles(q + 1))
                    .filter(|q| is_life(*q))
                    .map(|q| g.tok(q).payload()),
            );
        }
        let closure =
            t == kw(s::FN) || t.kind() == k::IDENT && matches!(g.name(t.payload()), "Fn" | "FnMut" | "FnOnce");
        if closure && g.tok(q + 1).kind() == k::LP {
            within = after(q + 1);
            if g.tok(within) == k::ARROW {
                within = type_end(g, within + 1, f.body());
            }
        }
        if t == name && g.tok(q + 1) == k::LT {
            let mut seen: Vec<u32> = vec![];
            for q in (q + 2..g.skip_angles(q + 1)).filter(|q| is_life(*q)) {
                let l = g.tok(q).payload();
                if l == s::STATIC || bound.contains(&l) || l == s::UNDERSCORE && q < within {
                    fail(place(q), format!("expected generic lifetime parameter, found `'{}`", g.name(l)));
                }
                if l != s::UNDERSCORE && seen.contains(&l) {
                    fail(place(q), "non-defining opaque type use in defining scope");
                }
                seen.push(l);
            }
        }
        q += 1;
    }
}
/// Where the last value of the block at `body` begins, or its last statement.
pub fn last_value(g: &G, body: u32) -> u32 {
    let end = body + g.tok(body).payload();
    let (mut q, mut last) = (body + 1, body + 1);
    while q < end {
        let t = g.tok(q);
        if matches!(t.kind(), k::LP | k::LB | k::LC) {
            q += t.payload();
        }
        if t == k::SEMI && q + 1 < end {
            last = q + 1;
        }
        q += 1;
    }
    last
}
/// The end of the type at `q`: the first token before `end` that is in no group and cannot go on with it.
fn type_end(g: &G, mut q: u32, end: u32) -> u32 {
    while q < end {
        match g.tok(q).kind() {
            k::LP | k::LB => q += g.tok(q).payload(),
            k::LT => {
                q = g.skip_angles(q);
                continue;
            }
            k::RP | k::RB | k::LC | k::COMMA | k::PLUS | k::GT => return q,
            k::KW if g.tok(q) == kw(s::WHERE) => return q,
            _ => {}
        }
        q += 1;
    }
    end
}
/// Tells who defines the opaque types of aliases and of associated types: who names the alias in
/// `#[define_opaque(..)]`, or has it in its body; for an associated type the items of the same impl that have it in
/// their signature.
#[cold]
pub fn link(g: &G, fx: &mut Fx) {
    let of_alias = |it: ATyId| g.atys[it].stands == StandsBits::ALIAS;
    let add = |f: FnId, it: ATyId| {
        let mut last = g.fns[f].opaques.get();
        while let Some(i) = last {
            let x = &g.atys[i];
            if x.stands.get() == Stands::Defines(it) {
                return;
            }
            last = x.before();
        }
        let i = g.atys.add(AType {
            name: g.fns[f].opaques.bits(),
            of: Told::new(Giver::Fn(f).into()),
            tok: g.atys[it].tok,
            b0: BoundId::default(),
            nb: 0,
            hid: Told::new(None),
            defines: Maybe::NONE,
            end: Told::new(None),
            gt: 0,
            np: 0,
            w0: BoundId::default(),
            nw: 0,
            rlx: false,
            sized: false,
            has_size: false,
            stands: Stands::Defines(it).into(),
            alias: Maybe::NONE,
        });
        g.fns.at(f).opaques = Some(i).into();
        let x = &g.atys[it];
        if x.of.peek().get() == Giver::Alias {
            x.of.set(Giver::Fn(f).into());
        }
    };
    let addk = |c: ConstId, it: ATyId| {
        let mut l = g.kdefs.lock().unwrap();
        if !l.contains(&(c, it)) {
            l.push((c, it));
        }
    };
    let (fns, ks, types) = (g.own_fns(), g.own_consts(), g.own_atys());
    let at = g.definers.lock().unwrap().clone();
    for q in at {
        let end = q - 1 + g.tok(q - 1).payload();
        let (f, c) = match crate::attr::fn_behind(g, q) {
            Some(s) => (fns.clone().find(|f| g.fns[*f].sig == s), None),
            None => (None, crate::attr::const_behind(g, q).and_then(|s| ks.clone().find(|c| g.consts[*c].tok == s))),
        };
        // What waited for a macro was read twice, at two places.
        let m = match (f, c) {
            (Some(f), _) => g.fns[f].module,
            (_, Some(c)) => g.consts[c].module,
            _ => continue,
        };
        fx.reset();
        fx.module = m;
        let mut p = q;
        while p < end {
            let (start, mut cur) = (p, Def::NONE);
            loop {
                let t = g.tok(p);
                if t == k::PATH {
                    p += 1;
                    continue;
                }
                if t.kind() != k::IDENT && t.kind() != k::KW {
                    fail(p, "malformed `define_opaque` attribute input");
                }
                cur = if cur.is_none() {
                    fx.first(m, t.payload(), 0)
                } else if t == kw(s::SUPER) {
                    g.up(cur)
                } else {
                    g.member(cur, t.payload(), 0, m)
                };
                p += 1;
                if g.tok(p) != k::PATH {
                    break;
                }
            }
            if cur.is_none() {
                fail(
                    start,
                    format!(
                        "cannot find type alias or associated type with opaque types `{}` in this scope",
                        g.name(g.tok(p - 1).payload())
                    ),
                );
            }
            let tys = match dk(cur) {
                d::ALIAS => vec![fx.alias_ty(AliasId::of(cur))],
                d::TYPE
                    if di(cur) as u32 >= t::NPRIM
                        && di(cur) < g.tys.len()
                        && matches!(g.itself(cur.ty()), Some(Tk::Struct(_) | Tk::Enum(_))) =>
                {
                    g.all_fields(cur.ty()).iter().map(|x| x.2).collect()
                }
                _ => fail(start, "expected type alias or associated type with opaque types"),
            };
            let mut l = vec![];
            for ty in tys {
                g.opaques_in(ty, 0, &mut |it| of_alias(it), &mut l);
            }
            if l.is_empty() {
                fail(start, "item does not contain any opaque types");
            }
            if let (Some(f), d::ALIAS) = (f, dk(cur)) {
                g.uses.lock().unwrap().push((f, g.tok(p - 1)));
            }
            for it in l {
                if let Some(f) = f {
                    add(f, it);
                } else if let Some(c) = c {
                    addk(c, it);
                }
            }
            if p < end && g.tok(p) != k::COMMA {
                fail(p, "expected `,`");
            }
            p += 1;
        }
    }
    for it in types {
        let x = g.atys[it].clone();
        if !x.of.peek().is_opaque() || !x.stands.is_open() {
            continue;
        }
        if let Some(alias) = x.alias.get() {
            // What the alias asks of its arguments.
            let al = &g.aliases[alias];
            fx.reset();
            fx.used = true;
            fx.pl = al.gt;
            fx.module = al.module;
            fx.generics(al.gt, 0, false);
            let mut l = vec![];
            fx.param_bounds(al.gt, &mut l, false);
            fx.p = al.gt & !GC;
            fx.p = g.skip_angles(fx.p);
            fx.where_bounds(&mut l);
            // What stands for a constant is `Copy`: nothing to ask.
            l.retain(|b| {
                b.tr != COPY && b.tr != CLONE || !fx.psc.iter().any(|x| x.1 == b.args && x.2 != cgen::NO_CONST)
            });
            let y = g.atys.at(it);
            (y.w0, y.nw) = (g.bounds.extend(&l), l.len() as u32);
        }
        if x.stands == StandsBits::ALIAS {
            let len = |q: u32| g.tok(q).payload();
            if let Some(f) = fns
                .clone()
                .filter(|f| {
                    let b = g.fns[*f].body();
                    b != 0 && b < x.tok && x.tok < b + len(b)
                })
                .max_by_key(|f| g.fns[*f].body())
            {
                add(f, it);
                continue;
            }
            for c in ks.clone() {
                let mut q = g.consts[c].tok;
                if q > x.tok || q == 0 {
                    continue;
                }
                while !matches!(g.tok(q).kind(), k::SEMI | k::EOF) {
                    if matches!(g.tok(q).kind(), k::LC | k::LP | k::LB) {
                        if q < x.tok && x.tok < q + len(q) {
                            addk(c, it);
                            break;
                        }
                        q += len(q);
                    }
                    q += 1;
                }
            }
            continue;
        }
        let Stands::Impl(im) = x.stands.get() else { continue };
        let im = g.timpls[im];
        let t = g.traits[im.tr];
        let mut some = im.items == 0;
        for i in 0..t.nf + t.nc {
            let y = g.iitems[(im.items + i) as usize].def();
            if y.is_none() {
                continue;
            }
            if i >= t.nf {
                let (c, mut l) = (ConstId::of(y), vec![]);
                if c >= g.base.consts {
                    g.opaques_in(crate::ceval::type_of(g, c), 0, &mut |o| o == it, &mut l);
                    if !l.is_empty() {
                        addk(c, it);
                        some = true;
                    }
                }
                continue;
            }
            let f = FnId::of(y);
            if f < g.base.fns {
                continue;
            }
            let y = g.fns[f];
            fx.enter_wf(BoundId::default(), 0, Some(&y), y.sig);
            let mut l = vec![];
            for t in g.list(y.params).iter().copied().chain([y.ret]) {
                let t = fx.nz(t);
                let t = fx.norm(t, false);
                if !t.is_local() {
                    g.opaques_in(t, 0, &mut |o| o == it, &mut l);
                }
            }
            if !l.is_empty() {
                add(f, it);
                some = true;
            }
        }
        if !some {
            fail(x.tok, "unconstrained opaque type");
        }
    }
    // Who calls one of the others needs a look at its signature: values of these types are in there.
    let mut dummy = Maybe::NONE;
    for f in fns {
        let x = g.fns[f];
        if x.np != 0
            || x.opaques.is_some()
            || !g.list(x.params).iter().chain([&x.ret]).any(|t| {
                *t != Ty::NONE && !t.is_local() && g.hasj(*t) && {
                    let mut l = vec![];
                    g.opaques_in(*t, 0, &mut |o| g.atys[o].stands != StandsBits::RESULT, &mut l);
                    !l.is_empty()
                }
            })
        {
            continue;
        }
        if dummy.is_none() {
            dummy = Some(g.atys.add(AType {
                name: 0,
                of: Told::new(Giver::Alias.into()),
                tok: 0,
                b0: BoundId::default(),
                nb: 0,
                hid: Told::new(None),
                defines: Maybe::NONE,
                end: Told::new(None),
                gt: 0,
                np: 0,
                w0: BoundId::default(),
                nw: 0,
                rlx: false,
                sized: false,
                has_size: false,
                stands: StandsBits::DEFINES_NONE,
                alias: Maybe::NONE,
            }))
            .into();
        }
        g.fns.at(f).opaques = dummy;
    }
}
impl G {
    /// The opaque types in `t`, also in the bounds of these, that `yes` takes.
    fn opaques_in(&self, t: Ty, depth: u32, yes: &mut impl FnMut(ATyId) -> bool, out: &mut Vec<ATyId>) {
        if t == Ty::NONE || t.is_local() || depth > 40 || !self.hasp(t) {
            return;
        }
        let l: Vec<Ty> = match self.kind(t) {
            Tk::Proj(it, a) => {
                if self.opaque(it) && !out.contains(&it) && yes(it) {
                    out.push(it);
                    let x = self.atys[it].clone();
                    for b in self.bounds.slice(x.b0, x.nb as usize) {
                        self.opaques_in(b.args, depth + 1, yes, out);
                    }
                }
                vec![a]
            }
            Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().map(|i| *i).collect(),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Dyn(_, e, _) => {
                vec![e]
            }
            _ => return,
        };
        for x in l {
            self.opaques_in(x, depth + 1, yes, out);
        }
    }
    /// Does `t` name something whose form is known only when the opaque type in it is: an associated type of that, or a
    /// pointer to one that may lack a size?
    pub fn is_known_late(&self, t: Ty) -> bool {
        if !self.names_opaque_type(t) {
            return false;
        }
        let any = |all: List| self.list(all).iter().any(|part| self.is_known_late(*part));
        if mods(t) != 0 {
            let to = self.deref(t).1;
            let lacks_size =
                matches!(self.itself(to), Some(Tk::Proj(it, _)) if self.opaque(it) && self.may_lack_opaque(it));
            return lacks_size || self.is_known_late(to);
        }
        match self.kind(t) {
            Tk::Proj(it, args) => !self.opaque(it) || self.is_known_late(args),
            Tk::Tuple(all) | Tk::App(_, all) => any(all),
            Tk::Array(of, _) | Tk::Slice(of) | Tk::FnPtr(of, _) | Tk::FnDef(_, of) | Tk::Dyn(_, of, _) => {
                self.is_known_late(of)
            }
            _ => false,
        }
    }
    /// Is an opaque type a part of the name of `t`?
    pub(super) fn names_opaque_type(&self, t: Ty) -> bool {
        let mut first = vec![];
        self.opaques_in(t, 0, &mut |_| true, &mut first);
        !first.is_empty()
    }
    /// The closures in `t`, each with the arguments of the fn that it is in.
    pub fn closures_in(&self, t: Ty, out: &mut Vec<(CloId, Ty)>) {
        if t == Ty::NONE || !self.hasc(t) {
            return;
        }
        let l: Vec<Ty> = match self.kind(t) {
            Tk::Closure(c, a) => {
                out.push((c, a));
                return;
            }
            Tk::Tuple(a) | Tk::App(_, a) => self.list(a).iter().map(|i| *i).collect(),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => vec![e],
            _ => return,
        };
        for x in l {
            self.closures_in(x, out);
        }
    }
    /// Is a closure in `t` whose number is `from` or later?
    fn clo_in(&self, t: Ty, from: CloId) -> bool {
        if t == Ty::NONE {
            return false;
        }
        let list = |a: List| self.list(a).iter().any(|i| self.clo_in(*i, from));
        match self.kind(t) {
            Tk::Closure(c, a) => c >= from || self.clo_in(a, from),
            Tk::Tuple(a) | Tk::App(_, a) => list(a),
            Tk::Array(e, _)
            | Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::FnDef(_, e)
            | Tk::Dyn(_, e, _)
            | Tk::Proj(_, e) => self.clo_in(e, from),
            _ => false,
        }
    }
    /// The opaque types that const `c` defines.
    #[cold]
    pub fn const_defs(&self, c: ConstId) -> Vec<ATyId> {
        self.kdefs.lock().unwrap().iter().filter(|x| x.0 == c).map(|x| x.1).collect()
    }
    /// Is what opaque type `it` is told by a constant, and stays when a library is written? A number is not evaluated
    /// again, others are. Closures get other numbers then.
    pub fn told_by_const(&self, it: ATyId) -> bool {
        let hidden = self.atys[it].hid.get();
        hidden.is_some_and(|t| !self.clo_in(t, CloId::at(0))) && self.kdefs.lock().unwrap().iter().any(|x| x.1 == it)
    }
    /// Fails for an opaque type of an alias that nothing defines.
    #[cold]
    pub fn undefined(&self) {
        // Constants that a library evaluates again.
        let defined: Vec<ATyId> = self
            .kdefs
            .lock()
            .unwrap()
            .iter()
            .map(|x| x.1)
            .filter(|it| *it >= self.base.atys)
            .collect();
        for it in defined {
            crate::instances::ask_own(self, it);
        }
        for it in self.own_atys() {
            let x = &self.atys[it];
            if x.of.peek().is_opaque() && x.stands.is_open() && x.hid.get().is_none() {
                fail(x.tok, "unconstrained opaque type");
            }
        }
    }
}

use crate::layouts::{ASKED_IN_VAIN, IN_BODY, OWN_OPAQUE, SIZED};

/// While a body is read: what others have asked in vain comes back when it ends.
pub struct Asked(Vec<ATyId>, Vec<(ATyId, Ty)>, bool);

impl Asked {
    #[inline]
    pub fn none() -> Asked {
        Asked(ASKED_IN_VAIN.take(), OWN_OPAQUE.take(), IN_BODY.replace(true))
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        ASKED_IN_VAIN.set(std::mem::take(&mut self.0));
        OWN_OPAQUE.set(std::mem::take(&mut self.1));
        IN_BODY.set(self.2);
    }
}


/// Before the image of a library is saved, for which no body has been read yet: finds `AType::end` of each `impl Trait
/// + ?Sized` in it. What is wrong with a body is told when all are read.
pub fn ends(g: &G) {
    let lacking: Vec<ATyId> = g
        .own_atys()
        .filter(|&it| g.opaque(it) && g.atys[it].tok != 0 && g.may_lack_opaque(it))
        .collect();
    // Of fns that call each other the first may have to wait for the others.
    for _ in 0..2 {
        for &it in &lacking {
            if g.atys[it].end.get().is_none() {
                let _ = guard(|| crate::instances::ask_own(g, it));
            }
        }
    }
}

impl<'g> Fx<'g> {
    /// The body that was just checked is the one to be compiled: tells all what its opaque types are.
    pub fn publish(&self) {
        for (i, &(it, t)) in self.hidt.iter().enumerate() {
            let x = &self.g.atys[it];
            // With other arguments in the same body.
            if x.stands != StandsBits::RESULT && self.hidt[..i].iter().any(|h| h.0 == it && h.1 != t) {
                self.unlike_before();
            }
            // The same body, read again, has closures with other numbers.
            if x.stands != StandsBits::RESULT
                && x.hid.get().is_some_and(|before| before != t)
                && x.of.peek().as_fn() != self.cur
            {
                self.unlike_before();
            }
            if let Some(cur) = self.cur.filter(|_| {
                x.stands != StandsBits::RESULT && (x.hid.get().is_none() || x.of.peek().get() == Giver::Alias)
            }) {
                x.of.set(Giver::Fn(cur).into());
            }
            // Before the type itself: who finds that finds this, too.
            if self.g.may_lack_opaque(it) {
                self.g.atys[it].end.set(Some(self.g.size_end(t)));
            }
            self.g.atys[it].hid.set(Some(t));
        }
    }
    /// Body `f` was read. Was a pointer in it taken for thin that leads to an opaque type of `f` itself, and that has
    /// no size? Now this is known, and it has to be read once more.
    #[inline]
    pub(super) fn asked_in_vain(&mut self, f: FnId) -> bool {
        !ASKED_IN_VAIN.with_borrow(|all| all.is_empty()) && self.asked_in_vain1(f)
    }
    #[cold]
    fn asked_in_vain1(&mut self, f: FnId) -> bool {
        let g = self.g;
        let mut is_new = false;
        for it in ASKED_IN_VAIN.take() {
            let Some(found) = self.hidt.iter().find(|x| x.0 == it).map(|x| x.1) else {
                self.publish();
                fail(g.fns[f].sig, AGAIN);
            };
            let is_open = || matches!(g.itself(found), Some(Tk::Param(_))) || g.open_proj(found);
            let lacks_size = mods(found) == 0 && (g.tail(found) != SIZED || is_open());
            let is_told = OWN_OPAQUE.with_borrow(|own| own.contains(&(it, found)));
            if lacks_size && !is_told {
                OWN_OPAQUE.with_borrow_mut(|own| {
                    own.retain(|x| x.0 != it);
                    own.push((it, found));
                });
                is_new = true;
            }
        }
        is_new
    }
    /// Another fn has said something else.
    fn unlike_before(&self) -> ! {
        let mut at = self.cur.map_or(self.p.saturating_sub(1), |f| self.g.fns[f].sig);
        if self.cur.is_some() && self.g.tok(at).kind() == k::LP {
            at = crate::spans::sig_type(self.g, at, u32::MAX);
        }
        fail(at, "concrete type differs from previous defining opaque type use")
    }
}
