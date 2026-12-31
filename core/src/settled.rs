//! What the writer of instructions asks of types. `core/body` has settled them all, so nothing is open in them but the
//! parameters of a generic body, which each instance fills in.
use super::*;

impl<'g> Fx<'g> {
    /// `t` with what its associated types are, as far as that hangs on no parameter.
    pub fn nz(&self, t: Ty) -> Ty {
        if t == Ty::NONE || !self.g.hasj(t) {
            return t;
        }
        // The parameters stay.
        self.g.subst(t, &params(t::NPARAM))
    }
    /// `t` with the arguments that the body is written for.
    pub(super) fn as_made_for(&self, t: Ty) -> Ty {
        match self.made_for {
            Some(args) if self.g.hasp(t) => self.g.subst(t, self.g.tuple_of(args)),
            _ => t,
        }
    }
    /// A value whose register class only the instance knows: a bare parameter, or an associated type of one. It is kept
    /// in memory.
    pub(super) fn is_param(&self, t: Ty) -> bool {
        t.is_param() || t.is_row() && self.g.hasj(t) && matches!(self.g.itself(t), Some(Tk::Proj(..)))
    }
    pub(super) fn cls(&self, t: Ty) -> Cls {
        let g = self.g;
        if mods(t) != 0 {
            // A pointer to what may lack a size counts as thin: for types that do, the body is read once more.
            return if g.is_fat(t) {
                Cls::Fat
            } else {
                if self.gener && g.hasj(t) {
                    self.note_open(g.deref(t).1);
                }
                Cls::Scalar
            };
        }
        if t.is_prim() {
            return if matches!(t, t::UNIT | t::NEVER) {
                Cls::Unit
            } else if is_wide(t) {
                Cls::Agg
            } else {
                Cls::Scalar
            };
        }
        match g.look(t) {
            Tk::Enum(_) if g.is_cenum(t) => Cls::Scalar,
            Tk::FnPtr(_) => Cls::Scalar,
            _ => Cls::Agg,
        }
    }
    /// Notes what a pointer leads to that may lack a size in an instance, though no argument of that shows it.
    #[cold]
    fn note_open(&self, to: Ty) {
        let g = self.g;
        let is_open = || g.open_proj(to) || !to.is_prim() && g.tail(to) == OPEN_TAIL;
        if self.made_for.is_none() && mods(to) == 0 && is_open() {
            let mut open = self.b.open.borrow_mut();
            if !open.contains(&to) {
                open.push(to);
            }
        }
    }
    pub(crate) fn kind(&self, t: Ty) -> u8 {
        // A pointer to a fn is one, whatever the fn takes.
        if mods(t) != 0 || matches!(self.g.itself(t), Some(Tk::FnPtr(..))) {
            self.g.pk
        } else if !self.g.plain(t) {
            0
        } else {
            self.g.layout(t).kind
        }
    }
    /// As what a value travels whose class is `Agg`: `t` if by address, `NONE` if the instance says that. `G::inner`
    /// with what is known here.
    pub(super) fn moves(&self, t: Ty) -> Ty {
        let g = self.g;
        if self.is_param(t) {
            return Ty::NONE;
        }
        if mods(t) != 0 {
            return t;
        }
        if t.is_prim() {
            return t;
        }
        let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..)) = g.look(t) else {
            return t;
        };
        if g.adts[a].thin == Thin::No || g.own_inner(t) {
            return t;
        }
        if !g.plain(t) {
            return Ty::NONE;
        }
        let inner = g.inner(t);
        if g.by_addr(inner) {
            t
        } else {
            inner
        }
    }
    /// May a value of this type need drop?
    pub(crate) fn nd(&self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_prim() || !self.bdr {
            return false;
        }
        if !self.g.hasc(t) {
            return self.g.nd(t) != Answer::No;
        }
        let any = |l: List| self.g.list(l).iter().any(|part| self.nd(*part));
        match self.g.look(t) {
            Tk::Array(of, n) => !n.is_zero() && self.nd(of),
            Tk::Tuple(l) => any(l),
            Tk::App(a, l) => {
                let own = self.g.own_type(a);
                match self.g.nd(own) {
                    Answer::No => false,
                    Answer::Maybe => any(l) || self.g.nd_items(own, &mut vec![]),
                    _ => true,
                }
            }
            Tk::Closure(..) => match self.own_closure(t) {
                // What it keeps while it rests is known when its body is written.
                Some(c) => c.kind.is_block() || c.caps.iter().any(|c| self.nd(*c)),
                None => self.g.needs_drop(t),
            },
            Tk::Slice(of) => self.nd(of),
            // An opaque type may hold the closure that it was made for, or drop whatever it likes. Its instance tells.
            Tk::Proj(..) | Tk::Param(_) | Tk::Dyn(..) => true,
            // A pattern type and the like have no closure in them.
            Tk::Prim | Tk::Struct(_) | Tk::Enum(_) | Tk::Pattern(..) | Tk::Lifetime | Tk::PartOfObject | Tk::Error => false,
            Tk::Ptr(_) | Tk::FnPtr(..) | Tk::FnDef(..) | Tk::Val(..) => false,
        }
    }
    /// Has `t` nothing to drop, or only what a constant may drop? `is_copy`: of a
    /// parameter or an associated type, which else may be anything.
    pub(super) fn const_drop(&self, t: Ty, is_copy: &dyn Fn(Ty) -> bool) -> bool {
        let g = self.g;
        if !self.nd(t) {
            return true;
        }
        if self.is_param(t) || g.is_proj(t) {
            return is_copy(t);
        }
        if let Tk::Array(of, _) = g.kind(t) {
            return self.const_drop(of, is_copy);
        }
        let has_const_drop = |a: &Adt| {
            a.drop
                .get()
                .is_none_or(|im| g.timpls[im].konst && (!g.in_lib(a.module) || g.writes("const_destruct")))
        };
        !matches!(g.itself(t), Some(Tk::Dyn(..) | Tk::Tuple(..)))
            && g.adt(t).is_none_or(has_const_drop)
            && g.drop_fields(t).iter().all(|x| self.const_drop(x.2, is_copy))
    }
    /// Do arguments or the result of a C fn go where only its whole signature tells?
    #[inline(never)]
    pub(super) fn c_open(&self, f: &Func) -> bool {
        let is_odd = |t: &Ty| is_float(*t) || !matches!(self.cls(*t), Cls::Unit | Cls::Scalar);
        f.params.len() > 6 || f.win || self.g.list(f.params).iter().chain([&f.ret]).any(is_odd)
    }
    /// An instruction that is written without `core/lower`.
    pub(super) fn raw(&mut self, op: Op, x: Mode, ty: Ty, a: u32, b: u32) {
        self.b.insts.push(Inst { op: op.into(), uses: 0, x, ty, a, b });
    }
    /// Begins anew after an error, when the state is not to be trusted, and with `-Z body-order=alone`. Only the token
    /// space goes on.
    pub fn anew(&mut self) {
        let mut new = Fx::new(self.g);
        std::mem::swap(&mut new.x, &mut self.x);
        *self = new;
    }
    /// What `f` finds for a message, unless there is an error in what it reads.
    #[cold]
    pub fn unless_wrong<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        let found = crate::fail::unless_wrong(|| f(self));
        if found.is_none() {
            self.anew();
        }
        found
    }
    /// The parameters in these lists are in scope: of an impl or trait, and the item's own.
    pub(crate) fn enter_params(&mut self, module: ModId, of_trait: Option<TraitId>, lists: [u32; 2]) {
        use crate::door::declared::{read_or_fail, Reader};
        let params = read_or_fail(Reader::new(self.g).rows_of_params(module, of_trait, lists));
        self.psc = params.into_iter().map(|(name, ty, of)| (name, ty, of.unwrap_or(cgen::NO_CONST))).collect();
    }
    pub(super) fn lang_tr(&self, l: La) -> TraitId {
        self.g.lang_tr(l)
    }
}
impl G {
    /// Which parameters of a fn may lack a size.
    pub fn relaxed_of(&self, f: FnId) -> u64 {
        let fun = &self.fns[f];
        if f < NBF {
            return u64::MAX;
        }
        let known = match fun.of_trait() {
            Some(tr) => (!fun.sized && !self.self_sized(tr)) as u64,
            None if fun.home.is_impl() => self.timpls[fun.home.expect_impl()].rlx,
            None => 0,
        };
        if fun.derived() {
            // Of a tuple struct or variant as a fn: what its last field ends in has to be a value.
            let of_constructor = |a: AdtId| {
                let tail = self.adts[a].tail.term().as_param();
                let may_lack = |i: &u32| Some(*i) != tail && relaxed(self, a, *i);
                (0..fun.np.min(64) as u32).filter(may_lack).fold(0, |all, i| all | 1 << i)
            };
            let a = Some(fun.self_ty).filter(|ty| fun.home.is_own() && *ty != Ty::NONE);
            return a.and_then(|ty| crate::impls::adt_no(self, ty)).map_or(known, of_constructor);
        }
        let (relaxed, sized) = self.relaxed_read(fun);
        (known | relaxed) & !sized
    }
}
