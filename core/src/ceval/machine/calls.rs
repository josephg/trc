//! Calls: which fn is meant, what it gets, and what comes back.
use super::{frame::Next, *};
use crate::{
    builtin::routine_of,
    fx::wide::{native, shape},
};

/// The words of a call.
struct Site<'c> {
    /// The number of arguments, and flags.
    word: u32,
    /// Where the result goes, or `NOREF`.
    into: Ref,
    args: &'c [Ref],
    /// Of a call in a generic body: the type of each argument that is the address of a value, or `NONE`.
    types: Option<&'c [u32]>,
}
impl<'c> Site<'c> {
    fn of(b: &Ir<'c>, i: &Inst) -> Site<'c> {
        let words = &b.extra[i.b as usize..];
        let n = (words[0] & NARGS) as usize;
        let types = (i.op() == op::CALLG).then(|| &words[2 + n..2 + 2 * n]);
        Site { word: words[0], into: words[1], args: &words[2..2 + n], types }
    }
    fn has(&self, flag: u32) -> bool {
        self.word & flag != 0
    }
}
/// What a call leads to.
struct Callee {
    f: CallableBits,
    /// Its arguments, a tuple type, or `NONE` if it has no parameters.
    args: Ty,
    /// The value that is called, where that is a closure or a fn item. It is the first argument, which is not passed
    /// on.
    called: Option<Value>,
}

impl Machine<'_> {
    pub fn call(&mut self, f: &mut Frame, i: &Inst, ty: Ty) -> Next {
        let g = self.g;
        let site = Site::of(&f.b, i);
        let routine = (i.a & GENF != 0).then(|| routine_of(f.b.gcalls[(i.a & !GENF) as usize].0));
        if let Some(routine) = routine.flatten() {
            return self.call_routine(f, &site, routine);
        }
        let callee = self.callee(f, i, &site);
        let fun = callee.f.as_fn().map(|f| &g.fns[f]);
        let is = |what: u8| fun.is_some_and(|x| x.intr == what);
        let skip = callee.called.is_some() as usize;
        if is(intr::PANICF) {
            let message = site.args.get(skip).and_then(|p| self.message_at(self.get(f, *p)));
            if message.is_none() {
                let p = g.place(self.caller);
                eprintln!("DBG panic at {:?} caller {} depth {}", p, self.caller, self.depth);
            }
            self.panicked(message);
        }
        self.step();
        let mut args = self.args(f, &site, &callee, skip);
        let mut targs = callee.args;
        if fun.is_some_and(|x| x.vari) && i.a & GENF != 0 {
            let (types, _, named, _) = crate::cabi::callee(g, &f.b, i.a);
            self.pass_more(&mut args, &types, named as usize);
            let f = callee.f.expect_fn();
            targs = if g.fns[f].np == 0 {
                Ty::NONE
            } else {
                g.own_args(f, targs)
            };
        }
        let into = if site.into != NOREF {
            self.get(f, site.into)
        } else {
            Value::default()
        };
        let at = f.at();
        let caller = if f.b.track && !at.is_some_and(|a| a.here()) {
            self.caller
        } else {
            at.map_or_else(|| self.tok(), |a| a.tok)
        };
        if is(intr::CALLER) {
            return f.give(Value::object(crate::places::caller(g, caller)));
        }
        if is(intr::OTHER) {
            if let Some(v) = self.call_builtin(callee.f.expect_fn(), &args) {
                return f.give(v);
            }
        }
        if fun.is_some_and(|x| x.cabi && !x.has_body()) {
            if let Some(v) = self.call_soft(callee.f.expect_fn(), &args) {
                return self.wide_result(f, into, into.is_of_pointer(), v);
            }
        }
        let caller = std::mem::replace(&mut self.caller, caller);
        let result = self.run_fn(callee.f, targs, &args, into, g.limits());
        self.caller = caller;
        if site.has(GRET) {
            self.store_result(into, ty, result);
        }
        f.second = result[1];
        f.give(result[0])
    }
    /// Runs fn `f`; `most`: how many may be running.
    pub fn run_fn(&mut self, f: CallableBits, targs: Ty, args: &[Value], into: Value, most: u32) -> [Value; 2] {
        if self.depth >= most.min(1000) {
            self.bad("reached the configured maximum number of stack frames");
        }
        let code = self.code(f, targs);
        self.depth += 1;
        let result = match args {
            [p, n] if code.is_len && p.is_whole() && n.as_number().is_some() => [*n, Value::default()],
            _ => self.exec(&code, args, into),
        };
        self.depth -= 1;
        result
    }

    /// `args`, or `NONE` if `f` has no parameters.
    fn args_of(&self, f: FnId, args: Ty) -> Ty {
        if self.g.fns[f].np == 0 {
            Ty::NONE
        } else {
            args
        }
    }
    /// Which fn is called, as `Cg::call_val` finds it.
    fn callee(&self, f: &Frame, i: &Inst, site: &Site) -> Callee {
        let g = self.g;
        let (mut of, mut args) = if i.a & GENF == 0 {
            (FnId::at(i.a).into(), Ty::NONE)
        } else {
            self.generic_callee(f, i, site)
        };
        let is_made = |f: FnId| (FCALL..=FPTR).contains(&f);
        let is_of_trait = |f: &FnId| f.row() < g.fns.len() && !is_made(*f) && g.fns[*f].of_trait().is_some();
        if let Some(method) = of.as_fn().filter(is_of_trait) {
            if g.fn_virt(method.into(), args) {
                self.bad("methods of trait objects cannot be called in constants");
            }
            (of, args) = g.resolved(method, args);
        }
        let mut called = None;
        if of == FCALL {
            let (ty, value) = self.called_value(g.tuple_of(args)[0], self.get(f, site.args[0]));
            match g.tys[ty] {
                Tk::Closure(c, a) if mods(ty) == 0 => {
                    (of, args, called) = (CallableBits::closure(c), a, Some(value));
                }
                Tk::FnDef(h, a) if mods(ty) == 0 => {
                    (of, args) = if g.fns[h].of_trait().is_some() {
                        g.resolved(h, a)
                    } else {
                        (h.into(), self.args_of(h, a))
                    };
                    called = Some(value);
                }
                _ => {}
            }
        }
        let has_code = |f: FnId| f.row() < g.fns.len() && (f >= NBF || matches!(f, FSIZE | FALIGN | FSPREAD));
        if of.as_fn().is_some_and(|f| !has_code(f)) {
            self.bad("calls of closures, fn pointers and `clone` are not allowed in constants");
        }
        Callee { f: of, args, called }
    }
    /// What an entry of `gcalls` says.
    fn generic_callee(&self, f: &Frame, i: &Inst, site: &Site) -> (CallableBits, Ty) {
        let g = self.g;
        let has_choice = site.has(CHOICE);
        let (of, args, n) = f.b.gcalls[(i.a & !GENF) as usize + has_choice as usize];
        if has_choice && of.as_fn().is_some_and(|f| g.fns[f].np == 0) {
            return (of, Ty::NONE);
        }
        if n == TUPLE {
            return (of, f.ty_of(g, args));
        }
        let args = &f.b.gargs[args as usize..(args + n) as usize];
        let args: Vec<Ty> = args.iter().map(|t| f.ty(g, *t)).collect();
        (of, g.intern_tuple(&args))
    }
    /// The value of type `ty` that `value` leads to through references, and its type.
    fn called_value(&self, mut ty: Ty, mut value: Value) -> (Ty, Value) {
        while mods(ty) != 0 {
            ty = self.g.deref(ty).1;
            if self.g.is_fat(ty) {
                break;
            }
            value = self.load_word(value, 0);
        }
        (ty, value)
    }
    /// The registers that the callee gets. The first `skip` arguments are not passed on.
    fn args(&self, f: &Frame, site: &Site, callee: &Callee, skip: usize) -> Vec<Value> {
        let g = self.g;
        let mut args = Vec::with_capacity(site.args.len());
        if callee.f.is_closure() && g.clos[callee.f.expect_closure()].caps.peek().len() != 0 {
            args.push(callee.called.unwrap_or_default());
        }
        for (j, &arg) in site.args.iter().enumerate().skip(skip) {
            let a = self.get(f, arg);
            let Some(ty) = site.types.map(|types| types[j]).filter(|t| *t != NONE) else {
                args.push(a);
                continue;
            };
            // The address of a value whose class this body does not know.
            let ty = f.ty_of(g, ty);
            let kind = g.layout(ty).kind;
            if mods(ty) != 0 && g.is_fat(ty) {
                args.extend([self.load_word(a, 0), self.load_word(a, g.pw)]);
            } else if kind != 0 {
                args.push(self.load_scalar(a, 0, ty, kind));
            } else if !g.is_unit(g.inner(ty)) {
                args.push(a);
            }
        }
        args
    }
    /// Puts what a call has behind the first `n` parameters of a C fn, of these types, into memory, 16 bytes for each,
    /// as `intrinsics_::va_arg` takes it in constants.
    #[cold]
    fn pass_more(&mut self, args: &mut Vec<Value>, types: &[Ty], n: usize) {
        let g = self.g;
        let (named, more) = types.split_at(n);
        let named = named.iter().filter(|t| !g.is_unit(g.inner(**t))).count();
        self.memory.push(Block::new(16 * more.len(), 16));
        let list = Value::start_of(Target::own(self.memory.len() - 1));
        for (i, &ty) in more.iter().enumerate() {
            let (v, place, inner) = (args[named + i], list.moved(16 * i as i64), g.c_inner(ty));
            if g.by_addr(ty) {
                self.copy(place, v, inner, 1);
            } else {
                self.store(place, 0, g.layout(inner).size, v);
            }
        }
        args.truncate(named);
        args.push(list);
    }
    /// A generic body wants the result of type `ty` at an address, whatever its class.
    fn store_result(&mut self, into: Value, ty: Ty, [first, second]: [Value; 2]) {
        let g = self.g;
        let layout = g.layout(ty);
        if mods(ty) != 0 && g.is_fat(ty) {
            self.store(into, 0, g.pw, first);
            self.store(into, g.pw, g.pw, second);
        } else if layout.kind != 0 {
            self.store(into, 0, layout.size, first);
        }
    }

    /// A routine of the runtime.
    fn call_routine(&mut self, f: &mut Frame, site: &Site, routine: u32) -> Next {
        // Which arguments are wide, as bits, and is the result?
        let (wide, is_wide) = shape(routine);
        let arg = |(j, r): (usize, &Ref)| {
            let v = self.whole(f, *r);
            if wide >> j & 1 != 0 {
                self.load_wide(v)
            } else {
                v.bits() as u64 as u128
            }
        };
        let args: Vec<u128> = site.args.iter().enumerate().map(arg).collect();
        let v = native(routine, &args).unwrap_or_else(|| self.overflow(|| panics::OVERFLOWS.into()) as u128);
        let into = if is_wide {
            self.get(f, site.into)
        } else {
            Value::default()
        };
        self.wide_result(f, into, is_wide, v)
    }
    /// `v` is the result: at `into` if it `is_wide`, else in a register.
    fn wide_result(&mut self, f: &mut Frame, into: Value, is_wide: bool, v: u128) -> Next {
        if !is_wide {
            return f.give(Value::number(v as i64));
        }
        self.store_wide(into, v);
        Next::On
    }
}
