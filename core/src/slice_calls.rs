//! TRIAL: what bodies of the new reader call, by its names and today's: fns of the program by their order in the text,
//! those of the library by name.
use super::slice::*;
use super::*;
use common::code::{self as lc, View};
use common::types as lt;
use common::world as lw;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Names {
    /// Fns of the program: by the lab's number.
    own: HashMap<u32, FnId>,
    back: HashMap<FnId, u32>,
    fns: HashMap<String, Vec<FnId>>,
    traits: HashMap<String, Vec<TraitId>>,
    adts: HashMap<String, Vec<AdtId>>,
    adt: HashMap<u32, Result<AdtId, String>>,
}
thread_local! {
    static NAMES: RefCell<Option<Names>> = const { RefCell::new(None) };
}
fn with<T>(g: &G, w: &lw::World, f: impl FnOnce(&mut Names) -> T) -> T {
    let t = if COST.with(|c| *c) { ticks() } else { 0 };
    let r = NAMES.with(|n| f(n.borrow_mut().get_or_insert_with(|| Names::of(g, w))));
    if t != 0 {
        let mut a = AT.get();
        a[3] += ticks() - t;
        AT.set(a);
    }
    r
}
/// In which module of the library a type or fn is, if its name alone does not say.
fn home_of(name: &str) -> &'static str {
    match name {
        "Iter" | "IterMut" => "core::slice::iter",
        "IntoIter" => "alloc::vec::into_iter",
        "Map" | "Filter" | "Rev" | "Enumerate" => "core::iter::adapters",
        "Range" | "RangeInclusive" | "RangeFrom" | "RangeTo" | "RangeFull" => "core::ops::range",
        "from_elem" => "alloc::vec",
        "drop" => "core::mem",
        "Result" => "core::result",
        "Cell" => "core::cell",
        _ => "",
    }
}
impl Names {
    fn of(g: &G, w: &lw::World) -> Names {
        let mut n = Names::default();
        let mut own: Vec<FnId> = g.own_fns().filter(|f| !g.fns[*f].derived()).collect();
        own.sort_by_key(|f| g.fns[*f].sig);
        let mut by: HashMap<String, Vec<FnId>> = HashMap::new();
        for f in own {
            by.entry(g.name(g.fns[f].name).to_string()).or_default().push(f);
        }
        let mut labs: Vec<_> = w.all_fns().skip(w.library_fns).collect();
        labs.retain(|f| !matches!(w.func(*f).container, lw::Container::Constructor(..)));
        let mut nth: HashMap<String, usize> = HashMap::new();
        for f in labs {
            let name = w.text(w.func(f).name).to_string();
            let k = nth.entry(name.clone()).or_default();
            if let Some(x) = by.get(&name).and_then(|l| l.get(*k)) {
                n.own.insert(f.index() as u32, *x);
                n.back.insert(*x, f.index() as u32);
            }
            *k += 1;
        }
        for f in 1..g.fns.len() {
            let f = FnId::at(f as u32);
            n.fns.entry(g.name(g.fns[f].name).to_string()).or_default().push(f);
        }
        for t in 1..g.traits.len() {
            let t = TraitId::at(t as u32);
            n.traits.entry(g.name(g.traits[t].name).to_string()).or_default().push(t);
        }
        for a in 1..g.adts.len() {
            let a = AdtId::at(a as u32);
            n.adts.entry(g.name(g.adts[a].name).to_string()).or_default().push(a);
        }
        n
    }
}
pub fn lab_fn(g: &G, w: &lw::World, f: FnId) -> Option<lw::FnId> {
    with(g, w, |n| n.back.get(&f).copied()).map(|n| w.all_fns().nth(n as usize).unwrap())
}

impl<'g> Fx<'g> {
    pub(super) fn s_adt(&self, w: &lw::World, a: lw::AdtId) -> Res<AdtId> {
        let g = self.g;
        with(g, w, |n| {
            if let Some(r) = n.adt.get(&(a.index() as u32)) {
                return r.clone();
            }
            let name = w.text(w.adt(a).name);
            let is_lib = (a.index()) < w.library_adts;
            let empty = vec![];
            let l = n.adts.get(name).unwrap_or(&empty);
            let r = if is_lib {
                let home = home_of(name);
                let mut l: Vec<_> = l.iter().copied().filter(|a| g.in_lib(g.adts[*a].module)).collect();
                l.retain(|a| g.path_of(g.adts[*a].module).starts_with(home));
                match l[..] {
                    [a] => Ok(a),
                    _ => Err(format!("type {name}: {:?}", l.iter().map(|a| g.path_of(g.adts[*a].module)).collect::<Vec<_>>())),
                }
            } else {
                // Those of the program in their order.
                let k = w.all_adts().take(a.index()).skip(w.library_adts).filter(|x| w.text(w.adt(*x).name) == name).count();
                l.iter().copied().filter(|a| *a >= g.base.adts).nth(k).ok_or(format!("type {name}"))
            };
            n.adt.insert(a.index() as u32, r.clone());
            r
        })
    }
    fn s_trait(&self, w: &lw::World, t: lw::TraitId) -> Res<TraitId> {
        let g = self.g;
        with(g, w, |n| {
            let name = w.text(w.trait_(t).name);
            let is_lib = t.index() < w.library_traits;
            let all = n.traits.get(name).cloned().unwrap_or_default();
            if !is_lib {
                let k = w.all_traits().take(t.index()).skip(w.library_traits).filter(|x| w.text(w.trait_(*x).name) == name).count();
                return all.into_iter().filter(|t| *t >= g.base.traits).nth(k).ok_or(format!("trait {name}"));
            }
            match name {
                "Clone" => return Ok(CLONE),
                "Copy" => return Ok(COPY),
                "Drop" => return Ok(DROP),
                _ => {}
            }
            let mut l: Vec<_> = all.into_iter().filter(|t| *t < g.base.traits).collect();
            l.retain(|t| !g.path_of(g.traits[*t].module).starts_with("compiler_builtins"));
            match l[..] {
                [t] => Ok(t),
                _ => Err(format!("trait {name}: {:?}", l.iter().map(|t| g.path_of(g.traits[*t].module)).collect::<Vec<_>>())),
            }
        })
    }
    /// `<args[0] as Trait<args[1..]>>::Name`
    pub(super) fn s_assoc(&mut self, w: &lw::World, a: common::types::AssocId, args: &[Ty]) -> Res<Ty> {
        let g = self.g;
        let (tr, name) = w.assoc(a);
        let t = self.s_trait(w, tr)?;
        let x = &g.traits[t];
        let item = (0..x.nt).map(|i| x.t0.nth(i)).find(|i| g.name(g.atys[*i].name) == w.text(name)).ok_or("associated type")?;
        let t = g.intern(Tk::Proj(item, if args.len() == 1 { args[0] } else { g.intern_tuple(args) }));
        let t = self.nz(t);
        if t.is_local() { no("associated type") } else { Ok(t) }
    }
    /// The fn that the lab calls `id`, with its type arguments.
    pub(super) fn s_fn(&mut self, o: &mut Of, id: lw::FnId, args: Vec<Ty>) -> Res<(FnId, Vec<Ty>)> {
        let (g, w) = (self.g, o.w);
        let x = w.func(id);
        let name = w.text(x.name);
        if let lw::Container::Constructor(a, v) = x.container {
            let a = self.s_adt(w, a)?;
            let ad = &g.adts[a];
            let def = if ad.is_enum() { Def::new(d::VARIANT, ad.variants.nth(v).bits()) } else { Def::new(d::TYPE, a.bits()) };
            return if ad.is_enum() { Ok((g.ctor_fn(def), args)) } else { no("a struct as a fn") };
        }
        if id.index() >= w.library_fns {
            let f = with(g, w, |n| n.own.get(&(id.index() as u32)).copied()).ok_or(format!("fn {name}"))?;
            return Ok((f, args));
        }
        match x.container {
            lw::Container::Trait(t) => {
                let t = self.s_trait(w, t)?;
                let tr = &g.traits[t];
                let f = (0..tr.nf).map(|i| tr.f0.nth(i)).find(|f| g.name(g.fns[*f].name) == name).ok_or(format!("fn {name} of a trait"))?;
                if g.fns[f].np as usize != args.len() {
                    return no(format!("fn {name} of a trait has {} parameters, not {}", g.fns[f].np, args.len()));
                }
                Ok((f, args))
            }
            lw::Container::None => {
                let home = home_of(name);
                let l = with(g, w, |n| n.fns.get(name).cloned().unwrap_or_default());
                let is_it = |f: &FnId| {
                    let x = &g.fns[*f];
                    let of_lab = matches!(name, "tick" | "newline" | "fail");
                    x.home.is_own() && x.has_no_type() && x.np as usize == args.len()
                        && if of_lab { g.path_of(x.module) == "lab" } else { g.path_of(x.module) == home }
                };
                let l: Vec<_> = l.into_iter().filter(is_it).collect();
                match l[..] {
                    [f] => Ok((f, args)),
                    // `panic!()` where the crate of the cases is not there. What it says is not compared.
                    _ if name == "fail" => Ok((g.core_fn_at("panicking", "panic").ok_or("no panic")?, args)),
                    _ => no(format!("fn {name}: {}", l.len())),
                }
            }
            lw::Container::Impl(i) => {
                let of = w.impl_(i);
                let n = of.generics.names.len();
                let me = self.lty_world(o, of.self_ty)?;
                let me = g.subst(me, &args[..n]);
                let l = with(g, w, |n| n.fns.get(name).cloned().unwrap_or_default());
                for f in l {
                    let x = &g.fns[f];
                    if !x.home.is_own() || x.has_no_type() || !g.in_lib(x.module) {
                        continue;
                    }
                    let own = args.len() - n;
                    let mut l = vec![Ty::NONE; x.np as usize];
                    if (x.np as usize) < own || !self.s_bind(x.self_ty, me, &mut l) {
                        continue;
                    }
                    let at = l.len() - own;
                    l[at..].copy_from_slice(&args[n..]);
                    // An allocator, of which the lab knows nothing.
                    let global = g.adts[g.lang_adt(La::GLOBAL)].ty;
                    l.iter_mut().filter(|t| **t == Ty::NONE).for_each(|t| *t = global);
                    return Ok((f, l));
                }
                no(format!("fn {name} of {}", self.tn(me)))
            }
            lw::Container::Constructor(..) => unreachable!(),
        }
    }
    /// Is `t` the type `p` for some parameters?
    fn s_bind(&self, p: Ty, t: Ty, l: &mut [Ty]) -> bool {
        let g = self.g;
        if p.is_param() && mods(p) == 0 {
            let at = &mut l[p.param_number() as usize];
            if *at == Ty::NONE {
                *at = t;
            }
            return *at == t;
        }
        if mods(p) != 0 {
            return mods(t) != 0 && g.deref(p).0 == g.deref(t).0 && self.s_bind(g.deref(p).1, g.deref(t).1, l);
        }
        match (g.itself(p), g.itself(t)) {
            _ if p == t => true,
            (Some(Tk::App(a, x)), Some(Tk::App(b, y))) => {
                a == b && g.list(x).iter().zip(g.list(y)).all(|(x, y)| self.s_bind(*x, *y, l))
            }
            (Some(Tk::Slice(x)), Some(Tk::Slice(y))) => self.s_bind(x, y, l),
            _ => false,
        }
    }
    pub(super) fn s_call(&mut self, f: FnId, targs: &[Ty], l: &[E], ret: Ty) -> Res<E> {
        let g = self.g;
        let fun = &g.fns[f];
        let base = self.args.len();
        for e in l {
            self.push_val(*e);
        }
        if f == g.traits[CLONE].f0 {
            return Ok(self.clone_(base, ret, ND));
        }
        if fun.intr != 0 {
            let gv = self.ltl.len() as u32;
            self.ltl.extend(targs);
            return Ok(self.call_end(f, base, ND, gv, Ty::NONE));
        }
        if fun.cabi || fun.vari {
            return no("a C fn");
        }
        let target = if targs.is_empty() {
            f.bits()
        } else {
            let at = self.b.gargs.len() as u32;
            self.b.gargs.extend(targs);
            self.b.gcalls.push((f.into(), at, targs.len() as u32));
            GENF | (self.b.gcalls.len() as u32 - 1)
        };
        let e = self.emit_call(target, ret, base, ND, 0);
        if g.loud && (fun.track || fun.home.as_trait().is_some()) {
            let i = self.last_call;
            self.tell_at(i, if fun.track { pn::CALL } else { pn::MAY });
        }
        Ok(e)
    }
    /// A call of a closure or of something else that is `Fn`: `e` is what the trait's fn has for `self`.
    pub(super) fn s_call_value(&mut self, o: &mut Of, mut e: E, l: &[E], ret: Ty, by: Option<CallBy>) -> Res<E> {
        let g = self.g;
        let mut kind = by.unwrap_or(CallBy::Fn);
        let mut ty = e.ty();
        let mut way = CallBy::FnOnce;
        while mods(ty) != 0 {
            let (k, to) = g.deref(ty);
            way = if k == MUTREF && way != CallBy::Fn { CallBy::FnMut } else { CallBy::Fn };
            let v = match self.pre0::<false>(e).v() {
                V::S(p) => V::L(p, 0),
                V::F(p, n) => V::F(p, n),
                _ => return no("what is called"),
            };
            e = E::new(to, v);
            ty = to;
        }
        if by == Some(CallBy::FnOnce) && way != CallBy::FnOnce {
            kind = way;
        }
        match g.itself(ty) {
            Some(Tk::FnDef(f, a)) => {
                let a = g.tuple_of(a).to_vec();
                return self.s_call(f, &a, l, ret);
            }
            Some(Tk::FnPtr(..)) => {
                let base = self.args.len();
                let e = self.pre0::<false>(e);
                self.push_arg(e);
                return self.s_indirect(FPTR, vec![ty], base, l, ret);
            }
            Some(Tk::Closure(..) | Tk::Param(_)) => {}
            _ if self.is_param(ty) => {}
            _ => return no(format!("a call of {}", self.tn(ty))),
        }
        let once = kind == CallBy::FnOnce && self.nd(ty);
        let p = match e.v() {
            V::L(p, 0) | V::M(p, 0) => p,
            V::L(p, off) | V::M(p, off) => self.addr(p, off),
            V::Unit => self.imm(1),
            _ => return no("what is called is in no memory"),
        };
        let base = self.args.len();
        let t0 = self.pos();
        self.args.push((p, t0));
        let mut args = vec![ty];
        if self.is_param(ty) {
            let l: Vec<Ty> = l.iter().map(|e| e.ty()).collect();
            args.extend([if l.is_empty() { t::UNIT } else { g.intern_tuple(&l) }, kind.tag()]);
        } else if kind == CallBy::FnOnce {
            args.push(t::UNIT);
        }
        if once && self.d.by_table {
            self.owe_called(o, ty, p);
        }
        let r = self.s_indirect(FCALL, args, base, l, ret)?;
        if g.loud && self.is_param(ty) {
            let call = self.last_call;
            self.tell_method(call, ty, kind);
        }
        if once && !self.dead {
            self.owed_called(o);
            self.drop_at(ty, p, 0, NONE, Mode::OF_CALLEE);
        }
        Ok(r)
    }
    fn s_indirect(&mut self, f: FnId, args: Vec<Ty>, base: usize, l: &[E], ret: Ty) -> Res<E> {
        for e in l {
            self.push_val(*e);
        }
        let at = self.b.gargs.len() as u32;
        self.b.gargs.extend(&args);
        self.b.gcalls.push((f.into(), at, args.len() as u32));
        Ok(self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, 1))
    }
    pub(super) fn s_text(&mut self, w: &lw::World, s: common::token::Symbol) -> Res<E> {
        let common::token::Literal::Str(s) = w.symbols.literal(s) else { return no("text") };
        let n = self.imm(s.len() as i64);
        let o = self.g.new_obj(crate::glob::Obj { cst: false, ..crate::glob::Obj::constant(s.as_bytes().to_vec(), 1) });
        Ok(E::new(t::STR.with_pointer(REF), V::F(mk(OBJ, o), n)))
    }
    /// The bytes of a constant, and the addresses in it.
    fn s_bytes(&mut self, o: &mut Of, c: lc::ConstIx, out: &mut [u8], base: u32, rel: &mut Vec<(u32, u32, u32)>) -> Res<()> {
        let g = self.g;
        let (ty, what) = &o.code.consts[c.index()];
        let ty = self.lty(o, *ty)?;
        match what {
            lc::Const::Int(n) => {
                let k = out.len();
                out.copy_from_slice(&n.to_le_bytes()[..k]);
            }
            lc::Const::Empty => {}
            lc::Const::Tree { variant, parts } if !g.adt(ty).is_some_and(|a| a.is_enum()) => {
                g.layout(ty);
                for (n, c) in parts.iter().enumerate() {
                    let (fld, of) = match g.itself(ty) {
                        Some(Tk::Array(of, _)) => (n as u32, of),
                        _ => self.s_field(ty, *variant, n as u32)?,
                    };
                    let (at, size) = (g.field_off(ty, fld) as usize, g.layout(of).size as usize);
                    self.s_bytes(o, *c, &mut out[at..at + size], base + at as u32, rel)?;
                }
            }
            lc::Const::Str(s) => {
                let V::F(p, n) = self.s_text(o.w, *s)?.v() else { return no("text") };
                rel.push((base, ri(p) as u32, 0));
                let n = self.b.cval(n).unwrap();
                out[8..].copy_from_slice(&n.to_le_bytes());
            }
            lc::Const::Ref(c) => {
                let V::S(p) = self.s_lent_constant(o, ty, *c)?.v() else { return no("reference to a constant") };
                rel.push((base, ri(p) as u32, 0));
            }
            _ => return no("reference to a constant with a variant or an item"),
        }
        Ok(())
    }
    pub(super) fn s_lent_constant(&mut self, o: &mut Of, ty: Ty, c: lc::ConstIx) -> Res<E> {
        let g = self.g;
        let of = self.lty(o, o.code.consts[c.index()].0)?;
        if !self.conc(of) {
            return no("reference to a constant of open type");
        }
        let l = g.layout(of);
        let mut b = vec![0; l.size as usize];
        let mut relocs = vec![];
        self.s_bytes(o, c, &mut b, 0, &mut relocs)?;
        relocs.sort();
        let i = g.new_obj(crate::glob::Obj { cst: false, relocs, ..crate::glob::Obj::constant(b, 1 << l.lg) });
        Ok(E::new(ty, V::S(mk(OBJ, i))))
    }
    /// `println!` and `format!`: `args` is a tuple of references.
    fn s_format(&mut self, text: &str, args: E, ret: Ty, print: bool, line: bool) -> Res<E> {
        let g = self.g;
        let tys = if args.ty() == t::UNIT { vec![] } else { g.tuple_of(args.ty()).to_vec() };
        let mut l = vec![];
        for (n, ty) in tys.into_iter().enumerate() {
            let (V::M(p, off) | V::L(p, off)) = args.v() else { return no("arguments of a text") };
            let at = if self.conc(args.ty()) {
                V::L(p, off + g.field_off(args.ty(), n as u32) as u32)
            } else {
                let q = self.addr(p, off);
                V::L(self.e1(op::FIELD, args.ty(), q, n as u32), 0)
            };
            let V::S(r) = self.pre0::<false>(E::new(ty, at)).v() else { return no("an argument without a size") };
            l.push((g.deref(ty).1, r));
        }
        let e = self.s_arguments(text, &l, line).ok_or("a name in a text")?;
        let (name, home) = if print { ("_print", "std::io::stdio") } else { ("format", "alloc::fmt") };
        let f = NAMES.with(|n| n.borrow().as_ref().unwrap().fns.get(name).cloned().unwrap_or_default());
        let f = f.into_iter().find(|f| g.path_of(g.fns[*f].module) == home).ok_or(format!("no {home}::{name}"))?;
        self.s_call(f, &[], &[e], ret)
    }
    /// `Op::Call`.
    pub(super) fn s_called(&mut self, o: &mut Of, x: lc::Inst) -> Res<E> {
        let g = self.g;
        let ret = self.lty(o, x.ty)?;
        let mut l = vec![];
        for n in 0..x.n as usize {
            let a = o.code.lists[x.a as usize + n];
            let e = self.s_operand(o, a)?;
            // Later arguments do not change it, but the callee may, by a reference to the same place.
            l.push(if let (View::Copy(_), true) = (a.view(), false) { self.temp(e) } else { e });
        }
        let tys = lt::TypesOf { world: o.w, own: &o.code.types };
        match o.code.callees[x.b as usize] {
            lc::Callee::Fn { id, .. } if matches!(o.w.text(o.w.func(id).name), "print_these" | "print_same_line" | "format_these") => {
                let name = o.w.text(o.w.func(id).name);
                let (print, line) = (name != "format_these", name == "print_these");
                let View::Const(c) = o.code.lists[x.a as usize].view() else { return no("a text that is no literal") };
                let lc::Const::Str(s) = o.code.consts[c.index()].1 else { return no("a text that is no literal") };
                let common::token::Literal::Str(text) = o.w.symbols.literal(s) else { return no("text") };
                self.s_format(&text.to_string(), l[1], ret, print, line)
            }
            lc::Callee::Fn { id, args, .. } => {
                let args = tys.list(args).iter().map(|t| self.lty(o, *t)).collect::<Res<_>>()?;
                let (f, args) = self.s_fn(o, id, args)?;
                self.s_call(f, &args, &l, ret)
            }
            lc::Callee::Value => self.s_call_value(o, l[0], &l[1..], ret, None),
            lc::Callee::Closure { of, .. } => {
                let by = match o.w.text(o.w.func(of).name) {
                    "call" => CallBy::Fn,
                    "call_mut" => CallBy::FnMut,
                    _ => CallBy::FnOnce,
                };
                self.s_call_value(o, l[0], &l[1..], ret, Some(by))
            }
        }
        .inspect(|_| {
            let _ = g;
        })
    }

    // ------------------------------------------------------------ closures
    /// Gives each closure of a body its number and its captures' types, before anything is written.
    pub(super) fn s_closures(&mut self, w: &'static lw::World, code: &lc::Code) -> Res<Vec<Clos>> {
        let g = self.g;
        let mut l: Vec<Clos> = vec![Clos { id: CloId::at(0), ty: t::UNIT, caps: vec![] }];
        if code.fns.len() == 1 {
            return Ok(l);
        }
        let np = self.cur.map_or(0, |f| g.fns[f].np as u32);
        let of = g.intern_tuple(&(0..np).map(Ty::param).collect::<Vec<_>>());
        let of = if np == 0 { t::UNIT } else { of };
        for _ in 1..code.fns.len() {
            let id = g.new_clo(crate::glob::Clo {
                tok: g.srcpos(self.p),
                konst: Told::new(false).peek(),
                st: Told::new(0),
                inner: Told::new(List::EMPTY),
                at: Told::new(0),
                caps: Told::new(List::EMPTY),
                real: Told::new(List::EMPTY),
                kind: Told::new(CloKind::Unread),
                params: Told::new(t::UNIT),
                ret: Told::new(t::UNIT),
                kept: ToldRef::new(None),
                within: Told::new(CloInBits::OTHER),
                up: Told::new(None),
                asy: false,
                sibling: Told::new(0),
                lends: Told::new(false),
                lent: Told::new(None),
            });
            l.push(Clos { id, ty: g.intern(Tk::Closure(id, of)), caps: vec![] });
        }
        for (n, f) in code.fns.iter().enumerate() {
            for i in f.insts.iter().filter(|i| i.op == lc::Op::Closure) {
                let tys = lt::TypesOf { world: w, own: &code.types };
                if let lt::TyKind::Closure(c) = tys.kind(i.ty) {
                    if n != 0 {
                        g.clos[l[c.index()].id].up.set(Some(l[n].id));
                    }
                }
            }
        }
        for n in 1..code.fns.len() {
            let mut o = Of::new(w, code, n as u32, l.clone());
            let f = &code.fns[n];
            let (mut caps, mut real) = (vec![], vec![]);
            for c in &f.captures {
                let ty = self.type_at(&mut o, c.place)?;
                let m = match c.by {
                    lc::By::Ref => REF,
                    lc::By::Mut => MUTREF,
                    lc::By::Move => {
                        caps.push(ty);
                        real.push(ty);
                        continue;
                    }
                };
                // As today: what is captured by reference is `&()` for the layout.
                caps.push(self.ptr_to(ty, m));
                real.push(self.ptr_to(ty, m));
            }
            let mut sig = f.signature.iter().map(|t| self.lty(&mut o, *t)).collect::<Res<Vec<_>>>()?;
            let ret = sig.pop().ok_or("a closure without a signature")?;
            l[n].caps = caps.clone();
            let params = if sig.is_empty() { t::UNIT } else { g.intern_tuple(&sig) };
            let tok = self.p;
            self.pclos.push(clo::PClo {
                id: l[n].id,
                kind: match f.kind {
                    Some(lc::ClosureKind::Fn) => CloKind::Fn,
                    Some(lc::ClosureKind::FnMut) => CloKind::FnMut,
                    _ => CloKind::FnOnce,
                },
                params,
                ret,
                caps,
                real,
                tok,
                at: vec![],
                lends: clo::Lends::No,
                body: Body::default(),
                why: [(NONE, 0); 2],
                once: false,
            });
        }
        Ok(l)
    }
    /// Writes the body of closure `n`, with the state of the fn around it put aside.
    pub(super) fn s_closure(&mut self, w: &'static lw::World, code: &lc::Code, n: usize, clos: &[Clos]) -> Res<()> {
        use std::mem::{replace, take};
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        inner.lib = self.b.lib;
        let outer = replace(&mut self.b, inner);
        let was = (self.ret, self.rdst, self.gret, take(&mut self.loopstack));
        let c = &self.pclos[n - 1];
        let (params, ret, some) = (c.params, c.ret, !c.caps.is_empty());
        let ptys: Vec<Ty> = if params == t::UNIT { vec![] } else { self.g.tuple_of(params).to_vec() };
        self.fresh_state();
        let env = self.newlocal(t::USIZE, 0);
        (self.rdst, self.gret, self.ret) = (ND, NOREF, ret);
        self.b.ret = ret;
        let pls = self.params(&ptys, ret, false);
        if some {
            self.b.params.insert(0, env);
        }
        let mut o = Of::new(w, code, n as u32, clos.to_vec());
        o.env = some.then_some((mk(LOC, env), clos[n].ty));
        let r = self.slice1(&mut o, &ptys, &pls);
        self.pls = pls;
        self.pclos[n - 1].body = replace(&mut self.b, outer);
        (self.ret, self.rdst, self.gret, self.loopstack) = was;
        self.fresh_state();
        r
    }
    fn fresh_state(&mut self) {
        (self.block_start, self.last_call, self.last_side, self.dead, self.div, self.ghost) = (0, 0, 0, false, false, false);
        (self.d.table_top, self.d.by_table) = (NONE, self.unw);
        self.d.table_keep.clear();
    }
    /// `Op::Closure`: takes the captures.
    pub(super) fn s_make_closure(&mut self, o: &mut Of, ty: lt::Ty) -> Res<E> {
        let (c, f) = o.closure_of(ty)?;
        let clo = o.clos[c].ty;
        let d = self.memlocal(clo);
        for (k, c) in f.captures.iter().enumerate() {
            let e = self.place_of(o, c.place)?;
            let e = match c.by {
                lc::By::Move => {
                    let v = self.pre0::<false>(e);
                    let v = if let V::L(p, off) = v.v() { E::new(v.ty(), V::M(p, off)) } else { v };
                    if self.nd(e.ty()) {
                        self.tell_flags(o, c.place, false)?;
                    }
                    v
                }
                by => {
                    let t = self.ptr_to(e.ty(), if by == lc::By::Mut { MUTREF } else { REF });
                    E::new(t, if let V::F(..) = e.v() { e.v() } else { self.addr_of0(e) })
                }
            };
            if self.cls(e.ty()) != Cls::Unit {
                let p = self.e1(op::FIELD, clo, d.p, k as u32);
                self.put(Dst { p, off: 0 }, e);
            }
        }
        Ok(E::new(clo, V::M(d.p, 0)))
    }
}
