//! Where a type must have a size, and has none or may have none: in the heads and signatures of items.
use super::*;

/// What `t` ends in: a tuple or struct has no size if its last field has none.
fn last_of(g: &G, mut t: Ty) -> Ty {
    loop {
        if mods(t) != 0 {
            return t::UNIT;
        }
        if t < t::NPRIM {
            return t;
        }
        if let Tk::Tuple(first, n) = g.tys[t as usize] {
            if n == 0 {
                return t::UNIT;
            }
            t = g.tylist[(first + n - 1) as usize];
            continue;
        }
        match g.tail_type(t) {
            t::UNIT => return t,
            tail => t = tail,
        }
    }
}

/// Where struct `adt` is applied to the parameter `arg` in the head of the item whose name, or `(`, is at `tk`.
#[cold]
fn application(g: &G, tk: u32, adt: u32, arg: Ty) -> Option<u32> {
    let name = name_of(g, arg, tk);
    in_head(g, tk, |q| is_application(g, q, adt, &name))
}

fn name_of(g: &G, ty: Ty, tk: u32) -> String {
    crate::wording::with_names(g, &g.tyname(ty), tk)
}

/// The first token of the head of the item with `tk` in it that `is_it`.
#[cold]
fn in_head(g: &G, tk: u32, is_it: impl Fn(u32) -> bool) -> Option<u32> {
    let is_item = |q: &u32| {
        let items = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE, s::CONST];
        items.iter().any(|word| g.tok(*q) == kw(*word))
    };
    let from = (tk.saturating_sub(1000)..tk).rev().find(is_item)?;
    (from..cond::end(g, tk)).find(|q| is_it(*q))
}

/// Is `(.., name, ..)` at `q`, a tuple of which `name` is not the last part?
#[cold]
fn is_tuple(g: &G, q: u32, name: &str) -> bool {
    let end = q + g.tok(q).payload();
    g.tok(q).kind() == k::LP
        && crate::spans::list(g, q + 1, end)
            .iter()
            .any(|p| g.tok(*p + 1) == k::COMMA && *p + 2 < end && g.tok_text(g.tok(*p)) == name)
}

/// Is `S<.., name, ..>` of struct `adt` at `q`?
#[cold]
pub fn is_application(g: &G, q: u32, adt: u32, name: &str) -> bool {
    let is_name = g.tok(q).kind() == k::IDENT && g.tok(q).payload() == g.adts[adt as usize].name;
    if !is_name || g.tok(q + 1) != k::LT {
        return false;
    }
    let end = g.skip_angles(q + 1) - 1;
    let is_arg = |p: &u32| (*p + 1 == end || g.tok(*p + 1) == k::COMMA) && g.tok_text(g.tok(*p)) == name;
    crate::spans::list(g, q + 2, end).iter().any(is_arg)
}

/// The first argument of the call of `f` that ends with the `)` at `close` whose type has the parameter `param`.
#[cold]
pub fn argument_with(g: &G, f: u32, param: u32, close: u32) -> Option<u32> {
    if g.tok(close).kind() != k::RP || f >= g.fns.len() as u32 {
        return None;
    }
    let fun = &g.fns[f as usize];
    let params = g.tylist.slice(fun.params as usize, fun.nparams as usize);
    let index = params.iter().position(|ty| g.occurs(*ty, param))?;
    let open = crate::attr::open_of(g, close);
    let is_method = fun.has_self && g.tok(open - 2) == k::DOT;
    let given = crate::recover::list(g, open + 1, close);
    given.get(index.checked_sub(is_method as usize)?).copied()
}

/// Of which struct in `ty` is `Self` an argument that needs a size?
#[cold]
pub fn needs_self(g: &G, ty: Ty) -> Option<u32> {
    match g.tys[(ty & BASE) as usize] {
        Tk::App(adt, first, n) => {
            let args = g.tylist.slice(first as usize, n as usize);
            let is_own = |(i, arg): (usize, &Ty)| *arg == t::PARAM0 && !relaxed(g, adt, i as u32);
            if args.iter().enumerate().any(is_own) {
                return Some(adt);
            }
            args.iter().find_map(|arg| needs_self(g, *arg))
        }
        Tk::Dyn(_, args, _) | Tk::FnPtr(args, _) => g.tuple_of(args).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Tuple(..) => g.tuple_of(ty & BASE).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Array(inner, _) | Tk::Slice(inner) | Tk::Ptr(inner) => needs_self(g, inner),
        _ => None,
    }
}

impl Fx<'_> {
    /// Is `t`, or what it ends in, a parameter or associated type that may have no size? `l`: the bounds there.
    fn may_lack_size(&self, t: Ty, l: &[Bound]) -> bool {
        let g = self.g;
        let is_open = |t: Ty| {
            if t.wrapping_sub(t::PARAM0) < t::NPARAM {
                t - t::PARAM0 < 64 && self.rlx >> (t - t::PARAM0) & 1 != 0 && !g.asks_size(t, l)
            } else {
                g.open_proj(t) && !g.proj_size(t, l)
            }
        };
        let mut t = last_of(g, t);
        // An impl may say what a projection is, for all parameters (zerocopy names the fields of a struct so).
        while is_open(t) {
            let Tk::Proj(it, args) = g.tys[t as usize] else {
                return true;
            };
            match g.type_by_impl(it, args, l, 0) {
                Some(told) if told != t && !g.no_size(told) => t = last_of(g, told),
                _ => return true,
            }
        }
        false
    }
    /// Rejects what has no size as an argument of a trait in the bounds `l`, unless that says `?Sized` of it. Those
    /// from `own` on are looked at. `tk`: the name of their item.
    pub fn sized_bounds(&self, l: &[Bound], own: usize, tk: u32) {
        let g = self.g;
        for (i, b) in l.iter().enumerate().skip(own) {
            if let Some(ty) = self.of_bound(b) {
                g.alone(|| {
                    if let Err(mut e) = crate::glob::guard(|| self.sized_args(ty, l, tk, false)) {
                        if self.has_bound_lifetime(b, ty) {
                            return;
                        }
                        // `Item = S<T>` is one thing to rustc.
                        if b.tr.is_trait() {
                            e.tok = self.clause(&l[..i], b, tk).unwrap_or(e.tok);
                        } else if g.tok(e.tok - 1) == k::EQ {
                            e.tok -= 2;
                        }
                        e.raise();
                    }
                });
            }
            if !self.has_args(b) {
                continue;
            }
            for (k, arg) in g.trargs(b.tr.expect_trait(), &b.args).iter().enumerate().skip(1) {
                g.alone(|| {
                    let told = crate::glob::guard(|| {
                        let lacks = mods(*arg) == 0 && *arg >= t::STR && self.has_no_size(*arg, l);
                        if lacks && !self.takes_any(b.tr.expect_trait(), k) {
                            self.reject_unsized(last_of(g, *arg), l, tk);
                        }
                        self.sized_args(*arg, l, tk, false);
                    });
                    if let Err(mut e) = told {
                        if self.has_bound_lifetime(b, *arg) {
                            return;
                        }
                        e.tok = self.clause(&l[..i], b, tk).unwrap_or(tk);
                        e.raise();
                    }
                });
            }
        }
    }
    /// Is `arg` in the bound `b` something that a lifetime of its `for<'a>` may be in? Of that rustc asks nothing.
    #[cold]
    fn has_bound_lifetime(&self, b: &Bound, arg: Ty) -> bool {
        let is_plain = arg == t::STR || arg.wrapping_sub(t::PARAM0) < t::NPARAM;
        !is_plain && self.g.binders.lock().unwrap().iter().any(|x| x.0 == *b)
    }
    fn has_no_size(&self, t: Ty, l: &[Bound]) -> bool {
        let last = last_of(self.g, t);
        last != t::UNIT && self.g.no_size(last) || self.may_lack_size(last, l)
    }
    /// The error for `t`, or for the type that the bounds `l` say it is.
    #[cold]
    fn reject_unsized(&self, t: Ty, l: &[Bound], tk: u32) -> ! {
        let told = l.iter().find_map(|b| self.g.bound_without_size(t, b));
        self.no_size(told.unwrap_or(t), tk)
    }
    /// Does trait `tr` say `?Sized` of its parameter `i`, `Self` counted?
    #[cold]
    fn takes_any(&self, tr: TraitId, i: usize) -> bool {
        let t = &self.g.traits[tr];
        t.gt == 0 || i > 63 || self.open_params(&mut vec![s::SELFTY], t.gt, t.tok) >> i & 1 != 0
    }
    /// Rejects parameters of this fn or impl that may have no size where the parts of `t` need one: only the last of a
    /// tuple does not. `l`: its bounds. `value`: a value of the type is passed.
    pub fn sized_args(&self, mut t: Ty, l: &[Bound], tk: u32, value: bool) {
        let g = self.g;
        let value = value && mods(t) == 0;
        while mods(t) != 0 {
            t = g.deref(t).1;
        }
        if !g.hasp(t) || self.rlx == 0 && !g.hasj(t) {
            return;
        }
        let open = |t: Ty| self.may_lack_size(t, l);
        // What a projection stands for is looked at where a value of it is used.
        let is_told = || g.hasj(t) && l.iter().any(|b| g.bound_without_size(t, b).is_some());
        if value && (last_of(g, t).wrapping_sub(t::PARAM0) < t::NPARAM && open(t) || is_told()) {
            self.reject_unsized(t, l, tk);
        }
        match g.tys[t as usize] {
            Tk::App(a, s, n) => {
                for i in 0..n {
                    let x = g.tylist[(s + i) as usize];
                    if !self.relaxed(a, i) && open(x) {
                        let at = guard(|| application(g, tk, a, x)).ok().flatten();
                        self.reject_unsized(x, l, at.unwrap_or(tk));
                    }
                    self.sized_args(x, l, tk, false);
                }
            }
            Tk::Tuple(s, n) => {
                for i in 0..n {
                    let x = g.tylist[(s + i) as usize];
                    if i + 1 != n && open(x) {
                        let at = guard(|| in_head(g, tk, |q| is_tuple(g, q, &name_of(g, x, tk)))).ok().flatten();
                        self.reject_unsized(x, l, at.unwrap_or(tk));
                    }
                    self.sized_args(x, l, tk, false);
                }
            }
            Tk::Array(e, _) | Tk::Slice(e) => {
                if open(e) {
                    self.reject_unsized(e, l, tk);
                }
                self.sized_args(e, l, tk, false)
            }
            // What it takes and gives is looked at where one is called.
            Tk::FnPtr(e, _) => {
                for i in g.tuple_of(e) {
                    self.sized_args(*i, l, tk, false);
                }
            }
            Tk::Proj(it, a) if !g.opaque(it) && g.atys[it as usize].np != 0 => {
                for (i, x) in g.tuple_of(self.own_split(it, a).1.unwrap()).iter().enumerate() {
                    if open(*x) && self.own_open(&g.atys[it as usize]) >> i & 1 == 0 {
                        self.reject_unsized(*x, l, tk);
                    }
                    self.sized_args(*x, l, tk, false);
                }
            }
            _ => {}
        }
    }
    /// Rejects parameters that may have no size as arguments of the trait in the head of an impl, unless that says
    /// `?Sized` of its own.
    #[cold]
    pub fn open_head(&self, tr: TraitId, args: &[Ty], l: &[Bound], tk: u32) {
        let g = self.g;
        let t = &g.traits[tr];
        let is =
            |t: &Ty| t.wrapping_sub(t::PARAM0) < 64 && self.rlx >> (*t - t::PARAM0) & 1 != 0 && !g.asks_size(*t, l);
        if t.tok == 0 || !args.iter().any(is) {
            return;
        }
        let r = if t.gt == 0 {
            0
        } else {
            self.open_params(&mut vec![s::SELFTY], t.gt, t.tok)
        };
        for (i, t) in args.iter().enumerate().filter(|x| is(x.1)) {
            if if i == 0 { g.self_sized(tr) } else { r >> i & 1 == 0 } {
                self.no_size(*t, tk);
            }
        }
    }
    /// The type `ty` that an impl gives the associated type `it`, whose size must be known unless that is `?Sized`.
    /// `own`: which of its own parameters are.
    #[cold]
    pub fn open_value(&mut self, im: &TImpl, it: u32, ty: Ty, own: u64, l: &[Bound]) {
        let (g, was) = (self.g, self.rlx);
        let l = &[g.bounds.slice(im.b0 as usize, im.nb as usize), l].concat()[..];
        self.rlx = if im.rlx == !0 { 0 } else { im.rlx } | own.checked_shl(im.np).unwrap_or(0);
        let mut end = ty;
        while mods(end) == 0 && g.tail_type(end) != t::UNIT {
            end = g.tail_type(end);
        }
        if !g.atys[it as usize].rlx
            && end.wrapping_sub(t::PARAM0) < 64
            && self.rlx >> (end - t::PARAM0) & 1 != 0
            && !g.asks_size(end, l)
        {
            self.no_size(ty, self.p - 1);
        }
        self.sized_args(ty, l, self.p - 1, false);
        self.rlx = was;
    }
    /// The type `ty` of a const of trait `tr`.
    #[cold]
    pub fn open_const(&mut self, tr: TraitId, ty: Ty, tk: u32) {
        let (g, was) = (self.g, self.rlx);
        let t = &g.traits[tr];
        if !g.hasp(ty) {
            return;
        }
        self.rlx = self.open_params(&mut vec![s::SELFTY], t.gt, t.tok) & !1 | !g.self_sized(tr) as u64;
        if self.rlx != 0 {
            self.sized_args(ty, g.bounds.slice(t.b0 as usize, t.nb as usize), tk, false);
        }
        self.rlx = was;
    }
    /// The same for what is applied in the fields of types and in the signatures of traits.
    pub fn open_decls(&mut self) {
        let g = self.g;
        let was = self.rlx;
        for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
            if a.np == 0 {
                continue;
            }
            self.rlx = self.open_params(&mut vec![], a.gt, a.wh);
            let l = g.bounds.slice(a.b0 as usize, a.nb as usize);
            crate::attr::each_field(g, a, true, |f| self.sized_args(f.ty, l, a.tok - 1, false));
            self.sized_bounds(l, 0, a.tok - 1);
        }
        for t in g.traits.slice(g.base.traits, g.own_traits().len()) {
            // `Self` is looked at by `self_by_value`, and those of the fn itself were by `fn_bounds`.
            let params = t.gt != 0 && self.open_params(&mut vec![s::SELFTY], t.gt, t.tok) != 0;
            for i in t.f0..t.f0 + t.nf {
                let f = &g.fns[i as usize];
                let sig = || g.tylist.slice(f.params as usize, f.nparams as usize).iter().chain([&f.ret]);
                if !params && !sig().any(|t| g.hasj(*t)) {
                    continue;
                }
                self.rlx = if params { self.relaxed_of(i as usize) & !1 } else { 0 };
                let l = [g.bounds.slice(f.b0 as usize, f.nb as usize), g.bounds.slice(t.b0 as usize, t.nb as usize)]
                    .concat();
                for t in sig() {
                    self.sized_args(*t, &l, f.sig, false);
                }
            }
        }
        self.open_bounds();
        self.rlx = was;
    }
    /// The same for the bounds of traits and fns.
    fn open_bounds(&mut self) {
        let g = self.g;
        for i in g.own_traits() {
            let t = &g.traits[i];
            let of_self = !g.self_sized(i) as u64;
            let of_trait = g.bounds.slice(t.b0 as usize, t.nb as usize);
            let types = g.atys.slice(t.t0 as usize, t.nt as usize);
            if !of_trait.iter().any(|b| self.has_args(b) || self.of_bound(b).is_some())
                && types.iter().all(|x| x.nb == 0)
            {
                continue;
            }
            let of_params = self.open_params(&mut vec![s::SELFTY], t.gt, t.tok) & !1;
            self.rlx = of_params | of_self;
            self.sized_bounds(of_trait, 0, t.tok - 1);
            for x in types.iter().filter(|x| x.nb != 0) {
                let own = if x.gt == 0 { 0 } else { self.own_open(x) };
                // An `impl Trait` in the result of a fn: what that says in its `where` holds, too.
                let of_fn = (x.name == s::IMPL)
                    .then(|| g.fn_around(t, x))
                    .flatten()
                    .map(|f| &g.fns[f as usize]);
                let is_sized = x.sized || of_fn.is_some_and(|f| f.sized);
                self.rlx = of_params | own.checked_shl(t.np).unwrap_or(0) | (of_self & !is_sized as u64);
                let of_fn = of_fn.map_or(&[][..], |f| g.bounds.slice(f.b0 as usize, f.nb as usize));
                let all = [of_trait, of_fn, g.bounds.slice(x.b0 as usize, x.nb as usize)].concat();
                self.sized_bounds(&all, of_trait.len() + of_fn.len(), x.tok - 1);
            }
        }
        for (i, f) in g.fns.slice(0, g.fns.len()).iter().enumerate().skip(g.base.fns as usize) {
            let l = g.bounds.slice(f.b0 as usize, f.nb as usize);
            // Those of the impl or trait are looked at there.
            let own = if f.home.is_own() { f.nib as usize } else { 0 };
            if f.derived() || !l[own..].iter().any(|b| self.has_args(b) || self.of_bound(b).is_some()) {
                continue;
            }
            self.rlx = self.relaxed_of(i);
            match f.of_trait() {
                Some(tr) => {
                    let t = &g.traits[tr];
                    let of_trait = g.bounds.slice(t.b0 as usize, t.nb as usize);
                    self.sized_bounds(&[of_trait, l].concat(), of_trait.len(), f.sig);
                }
                None => self.sized_bounds(l, own, f.sig),
            }
        }
    }
    /// The type with parts that bound `b` is about: `S<T>` of `S<T>: Clone` and of `I: Iterator<Item = S<T>>`.
    fn of_bound(&self, b: &Bound) -> Option<Ty> {
        let g = self.g;
        if b.args & LOCAL != 0 {
            return None;
        }
        let ty = if !b.tr.is_trait() { g.pair(b.args).1 } else { g.bself(b) };
        let mut inner = ty;
        while mods(inner) != 0 {
            inner = g.deref(inner).1;
        }
        (inner >= t::PARAM0 + t::NPARAM && g.hasp(inner)).then_some(ty)
    }
    /// Are there arguments in bound `b`, not only references or numbers, that may have no size?
    fn has_args(&self, b: &Bound) -> bool {
        let g = self.g;
        let is_plain = |ty: &Ty| mods(*ty) != 0 || *ty < t::STR;
        b.tr.is_trait() && b.args & LOCAL == 0 && {
            let of = &g.traits[b.tr.expect_trait()];
            of.np > 1 && !g.trargs(b.tr.expect_trait(), &b.args)[1..].iter().all(is_plain)
        }
    }
    /// Which parameters of the impl around `fun` are `?Sized`.
    pub(super) fn rlx_around(&mut self, fun: &Func) -> u64 {
        let g = self.g;
        if fun.igt == 0 || crate::inside() || fun.derived() {
            return 0;
        }
        if fun.home.is_impl() {
            return g.timpls[fun.home.expect_impl() as usize].rlx_said();
        }
        // The fns of an impl come one after the other.
        if self.rlx_impl.0 != fun.igt {
            let mask = if fun.home.is_own() {
                self.open_params(&mut vec![], fun.igt, 0)
            } else {
                0
            };
            self.rlx_impl = (fun.igt, mask);
        }
        self.rlx_impl.1
    }
    /// Which of `l` and the parameters at `gt` are `?Sized`, by what is said there and in the `where` at `wh`.
    pub(super) fn open_params(&self, l: &mut Vec<u32>, gt: u32, wh: u32) -> u64 {
        if gt == 0 {
            return 0;
        }
        let (mut r, mut szd) = (0, 0);
        self.g.generics(gt, |n, _| l.push(n));
        self.relaxed_in(l, &[(gt & !GC, 0), (wh, u32::MAX)], &mut r, &mut szd);
        r & !szd
    }
}
