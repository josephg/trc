//! Bodies, ready to be run.
use super::*;
use std::rc::Rc;

/// A body with what the interpreter asks of it all the time.
pub struct Code<'a> {
    body: Ir<'a>,
    /// What an instance has of its own.
    own: Option<Own>,
    /// The position of each label.
    pub labels: Vec<u32>,
    /// Of each local that is a scalar in memory: where.
    pub homes: Vec<Option<Home>>,
    /// It is `len` of a slice or `str`: loops call it in each round, and it is several calls deep.
    pub is_len: bool,
}
/// Where a scalar lives whose address is taken.
#[derive(Clone, Copy)]
pub struct Home {
    /// The second half of a fat pointer is behind the first, in this local.
    pub local: u32,
    pub off: u32,
    pub size: u32,
    pub is_signed: bool,
}
impl<'a> Code<'a> {
    /// Of a body as it is.
    pub fn new(g: &G, body: Ir<'a>) -> Code<'a> {
        Code::with(g, body, None)
    }
    /// The instance of `body` for `args`.
    fn instance(g: &G, body: Ir<'a>, args: Ty) -> Code<'a> {
        let mut own = Own::default();
        let ncalls = body.instance(g, args, &mut own).ncalls;
        Code::with(g, Ir { ncalls, ..body }, Some(own))
    }
    fn with(g: &G, body: Ir<'a>, own: Option<Own>) -> Code<'a> {
        let b = own.as_ref().map_or(body, |own| body.with(own));
        let (labels, homes) = (labels(&b), homes(g, &b));
        Code { body, own, labels, homes, is_len: false }
    }
    pub fn ir(&self) -> Ir<'_> {
        self.own.as_ref().map_or(self.body, |own| self.body.with(own))
    }
    /// What it asks of its constants must be so, also where it is never reached.
    fn checked(self, g: &G) -> Self {
        let b = self.ir();
        if b.deadb {
            b.required(g);
        }
        self
    }
}
fn labels(b: &Ir) -> Vec<u32> {
    let mut at = vec![0; b.labels.len()];
    for (i, x) in b.insts.iter().enumerate() {
        if x.op() == op::LABEL {
            at[x.a as usize] = i as u32;
        }
    }
    let meant = |mut l: usize| {
        while b.labels[l].alias != 0 {
            l = b.labels[l].alias as usize;
        }
        at[l]
    };
    (0..b.labels.len()).map(meant).collect()
}
fn homes(g: &G, b: &Ir) -> Vec<Option<Home>> {
    let home = |(i, l): (usize, &Local)| {
        if l.flags & MEM == 0 || l.flags & DFLAG != 0 {
            return None;
        }
        let word = |local: usize, off: u32| Home { local: local as u32, off, size: g.pw, is_signed: false };
        if i != 0 && b.locals[i - 1].flags & PAIR != 0 {
            return Some(word(i - 1, g.pw));
        }
        let kind = if l.ty == Ty::NONE {
            0
        } else {
            g.layout(res(g, b.ltres, l.ty)).kind
        };
        if kind == 0 {
            return (l.flags & PAIR != 0).then(|| word(i, 0));
        }
        Some(Home { local: i as u32, off: 0, size: 1 << (kind & 3), is_signed: kind & 4 != 0 })
    };
    b.locals.iter().enumerate().map(home).collect()
}

/// Is this in compiler_builtins? Its routines are not `const`, but operators on `f128` are.
fn is_routine(g: &G, tok: u32) -> bool {
    g.crate_at(tok).name == "compiler_builtins"
}
impl Machine<'_> {
    /// The body of fn `f` for `args` (a tuple type), or without parameters.
    pub fn code(&mut self, f: CallableBits, args: Ty) -> Rc<Code<'static>> {
        if let Some(code) = self.codes.get(&(f, args)) {
            return code.clone();
        }
        if let Some(f) = self.g.fn_of(f) {
            crate::wanted::note(self.g, f, crate::wanted::Why::Constant);
        }
        let code = Rc::new(if f.is_closure() {
            self.code_of_closure(f.expect_closure(), args)
        } else if f < NBF.into() {
            self.code_made(f.expect_fn(), args)
        } else {
            match self.code_of_fn(f.expect_fn(), args) {
                Ok(code) => code,
                Err(routine) => return self.code(routine.into(), args),
            }
        });
        self.codes.insert((f, args), code.clone());
        code
    }
    fn code_of_closure(&self, c: CloId, args: Ty) -> Code<'static> {
        let g = self.g;
        if !g.clos[c].konst && !is_routine(g, g.clos[c].tok) {
            self.bad("cannot call non-const closure in constants");
        }
        let kept = g.clo_ir(c, &mut None).expect("a closure that is called has IR");
        Code::instance(g, *kept, args)
    }
    /// The size or alignment of a type that ends in one without; the call of a fn with a tuple.
    fn code_made(&self, f: FnId, args: Ty) -> Code<'static> {
        let mut fx = Evaluator::new(self.g);
        let args = self.g.tuple_of(args);
        if f == FSPREAD {
            fx.spread(args);
        } else {
            fx.with_meta(f, args[0]);
        }
        Code::new(self.g, *fx.b.keep(self.g))
    }
    /// Or the routine that it stands for.
    fn code_of_fn(&self, f: FnId, args: Ty) -> Result<Code<'static>, FnId> {
        let g = self.g;
        let fun = &g.fns[f];
        // The routines for `f16` and `f128`, which core only declares.
        if !fun.has_body() && fun.cabi && g.in_core(fun.module) {
            if let Some(routine) = g.symbol_fn(g.link_name(fun)) {
                return Err(routine);
            }
        }
        if !fun.has_body() || !fun.konst && !g.in_core(fun.module) && !is_routine(g, fun.sig) {
            self.bad(format!("cannot call non-const function `{}` in constants", g.name(fun.name)));
        }
        // One where pointers to parameters may be fat, see `Fx::wide`.
        let mut kept = body_of(g, f, false);
        if fun.np != 0 && (g.tuple_of(args).iter().any(|t| g.no_size(*t)) || crate::instances::is_open(g, kept, args)) {
            kept = body_of(g, f, true);
        }
        let _shown = Shown::set(true);
        let code = if fun.np != 0 {
            Code::instance(g, *kept, args)
        } else if kept.late {
            Code::instance(g, *kept, g.intern_tuple(&[]))
        } else {
            Code::new(g, *kept)
        };
        let code = if f >= g.base.fns { code.checked(g) } else { code };
        Ok(Code { is_len: is_len(g, fun), ..code })
    }
}
fn is_len(g: &G, fun: &Func) -> bool {
    let me = fun.self_ty;
    let is_slice = || mods(me) == 0 && !me.is_local() && matches!(g.itself(me), Some(Tk::Slice(_)));
    g.name(fun.name) == "len"
        && g.in_core(fun.module)
        && fun.params.len() == 1
        && fun.home.is_own()
        && (me == t::STR || is_slice())
}
/// The IR of fn `f` for constants that call it; `wide`: see `Fx::wide`.
fn body_of(g: &G, f: FnId, wide: bool) -> &'static Kept {
    let known = || g.cbodies.lock().unwrap().get(&(f.into(), wide)).copied();
    known().unwrap_or_else(|| {
        let _turn = turn::take();
        if let Some(kept) = known() {
            return kept;
        }
        if !g.sigs.peek() {
            crate::decls::early_sig(g, f);
        }
        match g.other_owner(f) {
            Some(owner) => named::as_owner(g, owner, || read(owner, f, wide)),
            None => read(g, f, wide),
        }
    })
}
/// In its turn.
fn read(g: &G, f: FnId, wide: bool) -> &'static Kept {
    let mut fx = Evaluator::new(g);
    (fx.wide, fx.cread) = (wide, true);
    crate::image::within(g, g.fns[f].module, || fx.func(f));
    fx.wide = false;
    // What it is comes from the body as others see it: its closures have other numbers there, but look the same.
    let mut last = g.fns[f].opaques.get().filter(|_| fx.opqs);
    while let Some(it) = last {
        crate::instances::ask_own(g, it);
        last = g.atys[it].before();
    }
    let kept = fx.b.keep(g);
    fx.cread = false;
    drop(fx);
    g.cbodies.lock().unwrap().insert((f.into(), wide), kept);
    kept
}
