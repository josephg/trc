//! Constants with parameters, for certain arguments: `KInst`.
use super::{
    machine::{Destination, Start},
    named::cycle,
    place::Place,
    turn::{outer, Instance},
    *,
};
use std::collections::hash_map::Entry;

/// In place of a const: the value of a const parameter, for which `args` stands.
pub const CPAR: ConstId = ConstId::at(NONE);
/// The same for the halves of an `i128` or `u128`.
pub const CPAR_LO: ConstId = ConstId::at(NONE - 1);
pub const CPAR_HI: ConstId = ConstId::at(NONE - 2);

/// What `inst` is asked for, with its hash in `G::kmap`.
#[derive(Clone, Copy)]
struct Asked<'g> {
    g: &'g G,
    c: ConstId,
    args: Ty,
    hash: u64,
}
impl Asked<'_> {
    fn is_row(&self, row: u32) -> bool {
        let x = &self.g.kinsts[KInstId::at(row)];
        (x.c, x.args) == (self.c, self.args)
    }
    fn find(&self) -> Option<KInstId> {
        self.g.kmap.find(self.hash, |row| self.is_row(row)).map(KInstId::at)
    }
    /// Enters it, unless another thread was faster.
    fn add(&self, x: KInst) -> KInstId {
        let new = || self.g.kinsts.add(x).bits();
        KInstId::at(self.g.kmap.get(self.hash, |row| self.is_row(row), new))
    }
    fn empty(&self) -> KInst {
        let Asked { c, args, .. } = *self;
        KInst {
            c,
            args,
            scalar: false,
            over: false,
            holds: Holds::NOTHING,
            val: 0,
            obj: Told::new(0),
        }
    }
}

/// The value of const `c` for concrete arguments, as an index in `kinsts`. Any thread may ask, and evaluates it without
/// waiting for others that do the same: the first value is taken.
pub fn inst(g: &G, c: ConstId, args: Ty) -> KInstId {
    let hash = crate::util::mix((c.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15);
    let asked = Asked { g, c, args, hash };
    if let Some(i) = asked.find() {
        return i;
    }
    // Its value is there once, whatever checks the code has that asks first.
    let i = crate::fail::explained(|| g.for_data(|| evaluate(asked)), |error| with_instance(g, c, args, error));
    turn::pay_statics(g);
    i
}
fn evaluate(asked: Asked) -> KInstId {
    let Asked { g, c, args, .. } = asked;
    let _none = crate::pre::Reading::none();
    if turn::depth() > 2 * g.deep() as usize {
        cycle(g, c);
    }
    let Some(_instance) = Instance::begin(c, args) else {
        cycle(g, c)
    };
    if c >= CPAR_HI {
        return of_parameter(asked);
    }
    let (found, given) = g.resolve_const(c, args);
    let k = &g.consts[found];
    if k.np == 0 {
        need(g, found);
        asked.add(KInst {
            obj: k.obj.clone(),
            scalar: k.scalar.peek(),
            val: k.val.peek(),
            holds: k.holds.peek(),
            over: k.over.peek(),
            ..asked.empty()
        })
    } else if (found, given) != (c, args) {
        let same = g.kinsts[inst(g, found, given)].clone();
        asked.add(KInst { c, args, over: false, ..same })
    } else {
        of_constant(asked)
    }
}
/// The value that `args` is for a const parameter.
fn of_parameter(asked: Asked) -> KInstId {
    let Asked { g, c, args, .. } = asked;
    let value = match g.tys[args] {
        Tk::Val(ty, ..) if c == CPAR && !is_number(g, ty) => return outer(g, || of_tree(asked, ty)),
        Tk::Val(_, low, _) if c == CPAR_LO => Ty::of_bits(low),
        Tk::Val(_, _, high) if c == CPAR_HI => Ty::of_bits(high),
        _ => args,
    };
    asked.add(KInst { scalar: true, val: g.num(value), ..asked.empty() })
}
/// Is a constant argument of type `ty` a number, and not a tree of others?
fn is_number(g: &G, ty: Ty) -> bool {
    (t::BOOL..t::STR).contains(&ty) || mods(ty) == 0 && g.is_cenum(ty) && g.layout(ty).kind != 0
}
/// In its turn: a constant argument of type `ty` that is no number.
fn of_tree(asked: Asked, ty: Ty) -> KInstId {
    let Asked { g, args, .. } = asked;
    if let Some(i) = asked.find() {
        return i;
    }
    let mut fx = Evaluator::new(g);
    let _none = crate::pre::Reading::none();
    fx.whole_tree(ty, args);
    fx.finish();
    let o = run_read(g, &mut fx, 0, Destination::Fresh);
    drop(fx);
    asked.add(KInst { obj: Told::new(o), ..asked.empty() })
}
/// The value of constant `c` itself, which has parameters.
fn of_constant(asked: Asked) -> KInstId {
    let Asked { g, c, args, .. } = asked;
    let k = &g.consts[c];
    need(g, c);
    if k.state.get() != ValueIs::Known {
        cycle(g, c);
    }
    let Some(body) = g.kbodies.row(c).get() else {
        // One of a trait whose impl lacks it, which has been told: this only follows from that.
        fail(k.tok, format!("no value for a constant of `{}`", crate::lenient::WRONG));
    };
    let mut own = Own::default();
    let ir = body.instance(g, args, &mut own);
    let ty = g.subst(k.ty.peek(), g.tuple_of(args));
    let numbers = if ty == k.ty.peek() { depends(g, &ir) } else { None };
    let same = numbers.map(|n| (c, n));
    // The first with these numbers has the object for all.
    let shared = |i: KInstId| asked.add(KInst { c, args, ..g.kinsts[i].clone() });
    if let Some(numbers) = &same {
        let known = g.cnums.lock().unwrap().get(numbers).copied();
        if let Some(i) = known {
            return shared(i);
        }
    }
    turn::owe_statics();
    let start = Start { tk: k.tok, marks: &[], into: Destination::Constant, is_promoted: k.is_promoted() };
    let done = machine::run(g, &ir, start);
    valid::check(g, ty, done.obj, k.tok);
    let value = Place::whole(g, done.obj, ty);
    let number = value.number();
    let x = KInst {
        scalar: number.is_some(),
        val: number.unwrap_or(0),
        holds: value.holds(),
        over: done.overflows,
        obj: Told::new(done.obj),
        ..asked.empty()
    };
    let Some(numbers) = same else { return asked.add(x) };
    g.kinsts.has_room();
    let mut all = g.cnums.lock().unwrap();
    match all.entry(numbers) {
        Entry::Occupied(first) => shared(*first.get()),
        Entry::Vacant(place) => *place.insert(asked.add(x)),
    }
}

/// `error` came up in the evaluation of `c` for `args`: if it is in the text of that, it is told which one it was.
#[cold]
fn with_instance(g: &G, c: ConstId, args: Ty, error: CompileError) -> CompileError {
    let of = &g.consts[c];
    let is_said = error.more.as_ref().is_some_and(|more| !more.label.is_empty());
    if args == Ty::NONE {
        // One without arguments is found by its text.
        return error;
    }
    let given = g.tuple_of(args);
    if is_said || given.is_empty() || !error.has_code("E0080") || !g.own(of.tok) {
        return error;
    }
    let end = crate::fail::unless_wrong(|| g.skip_item(crate::attr::head_of(g, of.tok - 1)));
    if !end.is_some_and(|end| (of.tok..end).contains(&error.tok)) {
        return error;
    }
    let (tr, of_trait) = if let Some(tr) = of.home.as_trait() {
        (Some(tr), given.to_vec())
    } else if let Some(im) = of.home.as_impl() {
        let im = &g.timpls[im];
        let types = g.trargs(im.tr, &im.args).iter();
        (Some(im.tr), types.map(|ty| g.subst(*ty, given)).collect())
    } else if of.self_ty == Ty::NONE {
        // `const { .. }` in a fn with parameters: it has no name.
        return error;
    } else {
        (None, vec![g.subst(of.self_ty, given)])
    };
    let name = crate::typenames::telling(|| {
        let me = g.tyname(of_trait[0]);
        let Some(tr) = tr else {
            return match me.split_once('<') {
                Some((name, arguments)) => format!("{name}::<{arguments}"),
                None => me,
            };
        };
        let written = g.written_args(tr, of_trait[0], &of_trait[1..]);
        let names: Vec<String> = written.iter().map(|ty| g.tyname(*ty)).collect();
        format!("<{me} as {}{}>", g.name(g.traits[tr].name), crate::wording::listed(&names))
    });
    error.label(format!("evaluation of `{name}::{}` failed here", g.name(of.name)))
}

/// Does `t` depend on parameters, in the instance of a body?
fn is_open(t: Ty) -> bool {
    t != Ty::NONE && t.is_local()
}
/// The instance of const `c` for `args`, which have type parameters in them, if its value has nothing to do with these.
#[cold]
pub fn for_all(g: &G, c: ConstId, args: Ty) -> Option<KInstId> {
    let k = &g.consts[c];
    let c = match k.home.as_trait() {
        None => c,
        // The only impl of the trait is for all types.
        Some(tr) => {
            let mut all = g.impls_of(tr).into_iter();
            let (Some(i), None) = (all.next(), all.next()) else {
                return None;
            };
            let im = &g.timpls[i];
            if im.args != t::PARAM0 || im.np != 1 || k.np != 1 {
                return None;
            }
            match g.iitems[(im.items + g.iitem(c.def(), tr)) as usize] {
                ImplItem::NONE => return None,
                m => ConstId::of(m.def()),
            }
        }
    };
    need(g, c);
    let k = &g.consts[c];
    if k.np == 0 {
        return Some(inst(g, c, args));
    }
    if k.state.get() != ValueIs::Known || g.hasp(k.ty.peek()) {
        return None;
    }
    let mut own = Own::default();
    let b = g.kbodies.row(c).get()?.instance(g, args, &mut own);
    let asks = |i: &Inst| matches!(i.op(), op::SIZEOF | op::ACONST) && is_open(Ty::of_bits(i.b));
    let is_same = !b.insts.iter().any(|i| is_open(i.ty) || asks(i)) && depends(g, &b).is_some();
    is_same.then(|| inst(g, c, args))
}
/// The numbers that this instance of a constant's body depends on, if its parameters reach it in no other way: sizes
/// and the like of types, other constants. The library has a `Layout` for each type: it is evaluated once for each size
/// and alignment.
fn depends(g: &G, b: &Ir) -> Option<Vec<i64>> {
    if is_open(b.ret)
        || b.locals.iter().any(|l| is_open(l.ty))
        || b.gcalls.iter().any(|c| is_open(Ty::of_bits(c.1)))
        || b.paths.iter().any(|p| is_open(p.ty))
        || b.nodes.iter().any(|n| is_open(n.ty))
    {
        return None;
    }
    let (mut numbers, mut has_jumps) = (vec![], false);
    for i in b.insts {
        match i.op() {
            // What is perhaps never reached is not asked for.
            op::SIZEOF if is_open(i.ty) && !has_jumps => numbers.push(g.about(i.a, res(g, b.ltres, i.ty))),
            op::ACONST if is_open(Ty::of_bits(i.b)) && !is_open(i.ty) && !has_jumps => {
                let args = res(g, b.ltres, Ty::of_bits(i.b));
                numbers.push(g.kinsts[inst(g, ConstId::at(i.a), args)].number()?);
            }
            op::CALLG => {
                let x = i.b as usize;
                let n = (b.extra[x] & NARGS) as usize;
                let types = &b.extra[x + 2 + n..x + 2 + 2 * n];
                if is_open(i.ty) || types.iter().any(|t| is_open(Ty::of_bits(*t))) {
                    return None;
                }
            }
            op::FILL => return None,
            op::BRF | op::BRT | op::JMP | op::RET => has_jumps = true,
            _ if is_open(i.ty) || i.op().has_type_in_b() && is_open(Ty::of_bits(i.b)) => return None,
            _ => {}
        }
    }
    Some(numbers)
}

/// The object with the value of `kinsts[i]`.
pub fn obj(g: &G, i: KInstId) -> u32 {
    // Made later than the rest of the entry, so other threads may be looking.
    let o = &g.kinsts[i].obj;
    if o.get() == 0 {
        let _turn = turn::take();
        // Only a scalar has none.
        if o.peek() == 0 {
            o.set(g.new_obj(Obj::constant(g.kinsts[i].val.to_le_bytes().to_vec(), 8)));
        }
    }
    o.get()
}
