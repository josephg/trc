//! The one way in which the body of a fn is read for its instructions, whoever wants them. What it leaves behind is
//! there at the end or, if it has an error, not at all. It is checked once: other forms are made of that, `G::checked`.
use super::*;

/// For what the instructions of a fn's body are. All forms are of the same checked body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyForm {
    /// As it is checked, once. What it finds behind opaque types is so for all.
    Checked,
    /// The same once more, for whoever needs what that reading made and an image doesn't have.
    Again,
    /// For these arguments, of which some have no size: pointers to them have two words, see `Fx::made_for`.
    Wide(Ty),
    /// Not the body of a trait's fn but one that calls it through the vtable, for whoever needs its address.
    Thunk(Ty),
    /// For constants that call it, maybe with arguments as above.
    Constant(Option<Ty>),
}

impl Fx<'_> {
    /// Reads the body of fn `f`. Its instructions are in `self.b`, for whoever makes code of them at once.
    pub fn read_fn(&mut self, f: FnId, form: BodyForm) {
        self.made_for = match form {
            BodyForm::Wide(args) | BodyForm::Thunk(args) => Some(args),
            BodyForm::Constant(args) => args,
            BodyForm::Checked | BodyForm::Again => None,
        };
        self.thunk = matches!(form, BodyForm::Thunk(_));
        self.cread = matches!(form, BodyForm::Constant(_));
        let done = guard(|| self.func(f));
        // Also after an error: the next body is not for these arguments.
        (self.made_for, self.thunk, self.cread) = (None, false, false);
        done.unwrap_or_else(|error| error.raise());
        if form == BodyForm::Checked {
            self.publish();
        }
    }
    /// The same, for whoever keeps them.
    pub fn kept_fn(&mut self, f: FnId, form: BodyForm) -> &'static crate::ir::Kept {
        self.read_fn(f, form);
        let g = self.g;
        self.b.keep(g)
    }
    /// Compiles a body to IR in `self.b`.
    fn func(&mut self, f: FnId) {
        let form = if self.thunk {
            4
        } else {
            self.made_for.is_some() as u32 | (self.cread as u32) << 1
        };
        let _reading = (f < self.g.base.fns).then(|| crate::pre::Reading::body(f.bits(), form, self.made_for));
        crate::glob::GENERIC.set(self.g.fns[f].is_generic());
        let _asked = opaque::Asked::none();
        let noted = crate::lint::OfBody::begin();
        self.instructions_of(f);
        while self.asked_in_vain(f) {
            self.instructions_of(f);
        }
        noted.keep(self.g);
        if self.g.fns[f].is_generic() {
            crate::glob::GENERIC.set(false);
        }
    }
    /// Is there a bound without parameters that does not hold?
    fn has_vain_bound(&self, fun: &Func) -> bool {
        let g = self.g;
        let bounds = g.bounds.slice(fun.b0, fun.nb as usize).iter();
        // `Self: Sized` in an impl for `dyn Trait<T>`.
        let is_sized = |bound: &&Bound| bound.tr.as_trait().is_some_and(|tr| g.traits[tr].is(La::TSIZED));
        if bounds.clone().filter(is_sized).any(|bound| g.no_size(bound.args)) {
            return true;
        }
        let bounds = bounds.filter(|bound| !g.hasp(bound.args));
        let mut traits = bounds.filter_map(|bound| Some((bound.tr.as_trait()?, bound.args)));
        let none = g.within_nothing();
        traits.any(|(tr, args)| g.is_refused(&none, tr, args))
    }
    fn instructions_of(&mut self, f: FnId) {
        self.reset();
        let g = self.g;
        if g.lines {
            self.first_line(f);
        }
        let fun = &g.fns[f];
        (self.inbody, self.gener, self.cur) = (true, fun.is_generic(), Some(f));
        if f < g.base.fns || fun.konst && fun.is_generic() {
            self.drops_on();
        }
        // Bounds that never hold are allowed, but nobody can call such a fn, and there may be no code for it.
        if fun.nb != 0 && fun.opaques.is_none() && !fun.derived() && self.has_vain_bound(fun) {
            self.b.ret = t::UNIT;
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.dead = true;
            return self.finish();
        }
        let ret = self.nz(fun.ret);
        self.inner = fun.inner;
        (self.p, self.module, self.self_ty, self.ret) = (fun.sig + 1, fun.module, fun.self_ty, ret);
        self.b.ret = ret;
        (self.b.cabi, self.b.win, self.b.track) = (fun.cabi, fun.win, fun.track);
        let is_of_library = g.in_lib(fun.module);
        self.ub = g.ub && !is_of_library;
        if is_of_library {
            use crate::pre::*;
            self.b.lib = g.libopt as u8 * OPT | if self.unmarked(fun.sig) { NOCHK } else { DEPENDS };
        } else if fun.module < g.root.peek() {
            self.b.lib = self.checks(fun);
        } else if g.only_lib && crate::project::mixed_checks() {
            self.b.lib = self.checks_for_others(fun);
        }
        if fun.track && g.loud && !g.rt {
            self.b.def = g.srcpos(g.fn_start(fun));
        }
        self.unw = self.bdr && (g.unwind || g.unwinds && is_of_library);
        if g.unwinds && fun.cabi && !fun.derived() {
            let makes_panics = g.fns[FnId::at(g.lang[La::UNWPERS as usize].peek())].module;
            self.b.stop = if f.bits() == g.lang[La::UNWDROP as usize].peek() {
                crate::unwind::kind::DROP
            } else if !g.lets_out(fun) && (!g.in_core(fun.module) || fun.module == makes_panics) {
                crate::unwind::kind::ABORT
            } else {
                0
            };
        }
        let params = g.list(fun.params);
        if fun.cabi && !fun.win && !fun.derived() {
            self.c_vectors(params, ret, fun.sig - 1, false);
        }
        if self.thunk {
            let params: Vec<Ty> = params.iter().map(|ty| self.nz(self.as_made_for(*ty))).collect();
            return self.thunk(f, &params, self.nz(self.as_made_for(ret)));
        }
        self.text_of_body(f);
        self.finish()
    }
}
