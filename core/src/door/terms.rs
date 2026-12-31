//! Today's types as terms of the solver.
use super::*;
use crate::calls::ABIS;

pub const FOREIGN: u8 = 1;
const UNSAFE: u8 = 2;
pub const VARIADIC: u8 = 4;
/// What today's marks of a fn pointer say: the three above, and in the bits behind them the ABI by its number.
fn header(w: &Global, marks: u8) -> FnHeader {
    let abi = if marks & FOREIGN == 0 {
        "Rust"
    } else {
        ABIS[marks as usize >> 3]
    };
    FnHeader { abi: w.text(abi), safe: marks & UNSAFE == 0, variadic: marks & VARIADIC != 0 }
}
/// The other way. `abi`: the text in the header.
pub fn marks_of(header: FnHeader, abi: &str) -> u8 {
    let foreign = ABIS
        .iter()
        .position(|known| *known == abi)
        .map_or(0, |n| FOREIGN | (n as u8) << 3);
    foreign | if header.safe { 0 } else { UNSAFE } | if header.variadic { VARIADIC } else { 0 }
}
/// The header of a fn itself.
pub fn header_of(w: &Global, fun: &Func) -> FnHeader {
    let abi = if fun.cabi { ABIS[fun.abi as usize] } else { "Rust" };
    FnHeader { abi: w.text(abi), safe: !fun.unsaf && !fun.feat, variadic: fun.vari }
}

impl G {
    pub(crate) fn term(&self, ty: Ty) -> Term {
        let t = self.answers();
        if ty.is_param() && mods(ty) == 0 {
            return t.terms.make(Kind::Param(ty.param_number()), &[]);
        }
        // What a closure is, of a body that is still being read, is not known yet: that may not stay.
        if self.unread(ty) {
            return self.make_term(ty);
        }
        *t.by_type.get(ty, || self.make_term(ty))
    }
    pub(super) fn terms_of(&self, l: &[Ty]) -> Vec<Term> {
        l.iter().map(|t| self.term(*t)).collect()
    }
    pub(super) fn make_term(&self, ty: Ty) -> Term {
        let mut bound = vec![];
        if self.marked(ty) {
            self.bound_slots(ty, &mut 0, &mut bound);
        }
        Slots { g: self, bound, next: 0, types: 0, around: vec![], seen: vec![] }.term(ty)
    }
    /// What a constant argument with 128 bits is worth, whose row has two others for its halves.
    fn wide_value(&self, ty: Ty) -> Option<u128> {
        let Some(Tk::Val(t::I128 | t::U128, low, high)) = self.itself(ty) else {
            return None;
        };
        Some(self.num(Ty::of_bits(low)) as u64 as u128 | (self.num(Ty::of_bits(high)) as u64 as u128) << 64)
    }
    /// The arguments of the trait, then its own.
    pub(super) fn proj_args(&self, it: ATyId, args: Ty) -> Vec<Term> {
        let types = self.with_identity(it, self.terms_of(&self.types_of_item(it, args)));
        self.among_lifetimes(self.assoc_kinds(it), &types)
    }
    fn types_of_item(&self, it: ATyId, args: Ty) -> Vec<Ty> {
        let (of, own) = self.own_split(it, args);
        let mut l = self.trargs(self.trait_of(it), &of).to_vec();
        if self.atys[it].np != 0 {
            l.extend_from_slice(self.tuple_of(own));
        }
        l
    }
    /// The bounds of an `impl Trait` in the result of a trait's fn name it without the parameters of that fn: they
    /// mean those of the declaration.
    fn with_identity(&self, it: ATyId, mut l: Vec<Term>) -> Vec<Term> {
        let all = self.traits[self.trait_of(it)].np + self.atys[it].np;
        l.extend((l.len() as u32..all).map(|n| self.answers().terms.make(Kind::Param(n), &[])));
        l
    }
    /// The parameters from `first` on get a number that is higher by `count`.
    pub(super) fn moved_params(&self, term: Term, first: u32, count: u32) -> Term {
        if count == 0 {
            return term;
        }
        Terms::new(&self.answers().terms).map(term, &mut |terms, part, _| match terms.kind(part) {
            Kind::Param(n) if n >= first => Some(terms.make(Kind::Param(n + count), &[])),
            _ => None,
        })
    }
}

/// Goes through a type in the order in which today's marks count the places for a lifetime (`G::opened`), and makes its
/// term with the lifetimes that a `for<..>` in it binds. All others are erased.
struct Slots<'g> {
    g: &'g G,
    /// Which place, bound by which fn pointer or object, counted from the outside, and which of its lifetimes. Empty
    /// for most types: then the parts are terms that others have made.
    bound: Vec<(u32, u32, u32)>,
    next: u32,
    /// How many fn pointers and objects there were.
    types: u32,
    /// Those around the next place, innermost last.
    around: Vec<u32>,
    /// Which of their lifetimes have turned up in a term, in that order.
    seen: Vec<(u32, u32)>,
}
impl Slots<'_> {
    fn lifetime(&mut self) -> Term {
        let w = &self.g.answers().terms;
        let here = self.next;
        self.next += 1;
        let Some((_, of, which)) = self.bound.iter().find(|bound| bound.0 == here) else {
            return w.erased();
        };
        let Some(outwards) = self.around.iter().rev().position(|around| around == of) else {
            return w.erased();
        };
        let one = (*of, *which);
        if !self.seen.contains(&one) {
            self.seen.push(one);
        }
        let which = self.seen.iter().filter(|seen| seen.0 == *of).position(|seen| *seen == one);
        w.make(Kind::Bound(outwards as u16, which.expect("it is there") as u16), &[])
    }
    fn part(&mut self, ty: Ty) -> Term {
        if self.bound.is_empty() {
            self.g.term(ty)
        } else {
            self.term(ty)
        }
    }
    fn parts(&mut self, l: &[Ty]) -> Vec<Term> {
        l.iter().map(|ty| self.part(*ty)).collect()
    }
    /// A fn pointer or object begins: its number.
    fn begin(&mut self) -> u32 {
        self.types += 1;
        self.types - 1
    }
    /// How many lifetimes it binds, when all of it is read.
    fn count(&self, number: u32) -> u16 {
        self.seen.iter().filter(|seen| seen.0 == number).count() as u16
    }
    fn term(&mut self, ty: Ty) -> Term {
        let g = self.g;
        let w = &g.answers().terms;
        if ty.is_param() && mods(ty) == 0 {
            return w.make(Kind::Param(ty.param_number()), &[]);
        }
        if mods(ty) != 0 {
            let (kind, to) = g.deref(ty);
            let lifetime = (kind <= MUTREF).then(|| self.lifetime());
            let to = self.part(to);
            return match (kind, lifetime) {
                (REF, Some(lifetime)) => w.make(Kind::Ref(Mutability::Not), &[lifetime, to]),
                (_, Some(lifetime)) => w.make(Kind::Ref(Mutability::Mut), &[lifetime, to]),
                (CPTR, _) => w.make(Kind::Pointer(Mutability::Not), &[to]),
                _ => w.make(Kind::Pointer(Mutability::Mut), &[to]),
            };
        }
        if ty == t::UNIT {
            return w.unit();
        }
        match g.tys[ty] {
            Tk::Prim => match primitive(ty) {
                Some(p) => w.primitive(p),
                None => w.make(Kind::Other, &[]),
            },
            // A pattern type, which today's rows have as `Is<type, from, to>`.
            Tk::App(a, l)
                if g.is_lang(a, La::PATTERN)
                    && let [of, from, to] = *g.list(l)
                    && let (Some(from), Some(to)) = (g.wide_value(from), g.wide_value(to)) =>
            {
                w.make(Kind::Pattern(w.text(&format!("{from:x}-{to:x}"))), &[self.part(of)])
            }
            Tk::Struct(a) | Tk::Enum(a) => self.adt(a, &[]),
            Tk::App(a, l) => self.adt(a, g.list(l)),
            Tk::Tuple(l) => {
                let l = self.parts(g.list(l));
                w.make(Kind::Tuple, &l)
            }
            Tk::Array(of, n) => {
                let of = self.part(of);
                w.make(Kind::Array, &[of, g.term(g.len_ty(n))])
            }
            Tk::Slice(of) => {
                let of = self.part(of);
                w.make(Kind::Slice, &[of])
            }
            Tk::Ptr(to) => self.part(to),
            Tk::Param(n) => w.make(Kind::Param(n), &[]),
            Tk::Proj(it, args) if g.opaque(it) => {
                self.next += g.hidden_slots(it);
                let l = if args == t::UNIT {
                    vec![]
                } else {
                    self.parts(g.tuple_of(args))
                };
                w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &l)
            }
            Tk::Proj(it, args) => {
                let mut lifetimes = vec![];
                if g.is_hidden(it) {
                    self.next += g.hidden_slots(it)
                } else {
                    // In the order of `places`: its own, then those of its trait.
                    let own: Vec<Term> = (0..g.own_life_count(it)).map(|_| self.lifetime()).collect();
                    lifetimes.extend((0..g.trait_life_count(it)).map(|_| self.lifetime()));
                    lifetimes.extend(own);
                }
                let l = self.parts(&g.types_of_item(it, args));
                let mut l = g.among_lifetimes(g.assoc_kinds(it), &g.with_identity(it, l));
                let places = l.iter_mut().zip(g.assoc_kinds(it)).filter(|(_, kind)| **kind == ParamKind::Lifetime);
                places.zip(lifetimes).for_each(|((place, _), lifetime)| *place = lifetime);
                w.make(Kind::Assoc(ids::AssocId(it.bits())), &l)
            }
            Tk::FnDef(f, args) => {
                let (id, lifetimes) = match g.fns[f].constructs() {
                    Some(x) => {
                        let id = g.constructor(x);
                        let FnRow::Constructor(a, _) = g.fn_row(id) else {
                            unreachable!("it constructs")
                        };
                        (id, g.adt_lifes(a))
                    }
                    None => (ids::FnId(f.bits()), 0),
                };
                let mut l = vec![w.erased(); lifetimes as usize];
                l.extend(g.terms_of(g.tuple_of(args)));
                w.make(Kind::Function(id), &l)
            }
            Tk::FnPtr(l, _) => {
                let (params, ret, how) = g.ptr_sig(l);
                let number = self.begin();
                self.around.push(number);
                let mut l = self.parts(params);
                l.push(self.part(ret));
                self.around.pop();
                w.make(Kind::FnPointer(header(w, how), self.count(number)), &l)
            }
            Tk::Val(of, lo, hi) => {
                let size = match of {
                    t::BOOL | t::I8 | t::U8 => 1,
                    t::I16 | t::U16 => 2,
                    t::I32 | t::U32 | t::CHAR => 4,
                    t::I128 | t::U128 => 16,
                    _ => 8,
                };
                let narrow = (lo as u128 | (hi as u128) << 32) & (!0 >> (128 - 8 * size));
                let bits = g.wide_value(ty).unwrap_or(narrow);
                w.make(Kind::Value(w.text(&format!("{bits:x}/{size}"))), &[g.term(of)])
            }
            Tk::Dyn(d, l, _) => self.object(ty, d, l),
            Tk::Closure(c, args) if g.clos[c].kind.peek().is_block() => {
                let x = &g.clos[c];
                let args = g.tuple_of(args);
                let captured = g.list(x.real.peek()).iter().take(x.st.peek() as usize);
                // The places for a lifetime in these are none of the type.
                let captured = captured.map(|ty| g.term(g.subst(*ty, args))).collect::<Vec<_>>();
                let kind = x.kind.peek();
                let (resume, yields, returns) = if kind.is_coroutine() {
                    let (yields, returns) = g.pair(x.ret.peek());
                    (g.pair(x.params.peek()).1, yields, returns)
                } else if kind == CloKind::Async {
                    (t::UNIT, t::UNIT, x.ret.peek())
                } else {
                    (t::UNIT, x.ret.peek(), t::UNIT)
                };
                let ways = [resume, yields, returns].map(|ty| g.term(g.subst(ty, args)));
                // As with those of a `FnDef`: the marks of what is around count no places in them.
                let mut l = g.terms_of(args);
                l.push(w.unit());
                l.extend(ways);
                l.push(w.make(Kind::Tuple, &captured));
                w.make(Kind::Coroutine(numbers::of_row_of_coroutine(c)), &l)
            }
            Tk::Closure(c, around) => {
                let x = &g.clos[c];
                // As the reader writes it, see `Check::closure_kind`.
                let kind_of = |kind| match kind {
                    CallBy::Fn => Primitive::I8,
                    CallBy::FnMut => Primitive::I16,
                    CallBy::FnOnce => Primitive::I32,
                };
                let Some(by) = x.kind.peek().call() else { return w.make(Kind::Other, &[]) };
                let args = g.tuple_of(around);
                let of_closure = |ty: Ty| g.term(g.subst(ty, args));
                let captured: Vec<Term> = g.list(x.real.peek()).iter().map(|ty| of_closure(*ty)).collect();
                let signature = [x.params.peek(), x.ret.peek()].map(of_closure);
                let header = FnHeader { abi: w.text("rust-call"), safe: true, variadic: false };
                let mut l = g.terms_of(args);
                l.extend([
                    w.primitive(kind_of(by)),
                    w.make(Kind::FnPointer(header, 0), &signature),
                    w.make(Kind::Tuple, &captured),
                ]);
                let id = numbers::of_row_of_closure(c);
                // An `async` one gives another future if it is called by value or by the traits `Fn`.
                if let Some((by, _, gives)) = x.whole.get().and_then(|_| g.callable(ty)) {
                    l.push(w.make(Kind::Tuple, &[w.primitive(kind_of(by)), g.term(gives)]));
                    return w.make(Kind::AsyncClosure(ids::AsyncClosureId(id.0)), &l);
                }
                w.make(Kind::Closure(id), &l)
            }
        }
    }
    fn adt(&mut self, a: AdtId, types: &[Ty]) -> Term {
        let count = self.g.adt_lifes(a);
        let mut l: Vec<Term> = (0..count).map(|_| self.lifetime()).collect();
        l.extend(self.parts(types));
        self.g.answers().terms.make(Kind::Adt(ids::AdtId(a.bits())), &l)
    }
    fn object(&mut self, ty: Ty, d: u32, l: Ty) -> Term {
        let g = self.g;
        let w = &g.answers().terms;
        let (tr, items, autos) = g.shape(d);
        let l = g.tuple_of(l);
        let (args, values) = l.split_at(l.len() - items.len());
        let number = self.begin();
        // Its own lifetime is bound by what is around it.
        let mut parts = vec![self.lifetime()];
        if let Some(tr) = tr {
            self.around.push(number);
            let lifetimes = g.lifes_of(g.traits[tr].lt);
            let mut of_trait: Vec<Term> = lifetimes.map(|_| self.lifetime()).collect();
            of_trait.extend(self.parts(args));
            let mut values_of = vec![];
            for (it, value) in items.iter().zip(values) {
                // The arguments of the trait that has the item, which may be one above.
                let of = g.trait_of(*it);
                let me = g.dyn_bounds(ty).iter().find(|b| b.tr == of).map(|b| b.args);
                let above = me.map_or(vec![], |a| g.trargs(of, &a)[1..].to_vec());
                let mut l = if above == args && g.trait_kinds(of).len() == g.trait_kinds(tr).len() {
                    of_trait.clone()
                } else {
                    // Which lifetimes the trait above gets, today's rows don't say.
                    g.among_lifetimes(&g.trait_kinds(of)[1..], &g.terms_of(&above))
                };
                l.push(self.part(*value));
                values_of.push((*it, l));
            }
            self.around.pop();
            let count = self.count(number);
            parts.push(w.make(Kind::DynTrait(ids::TraitId(tr.bits()), count), &of_trait));
            for (it, l) in values_of {
                parts.push(w.make(Kind::DynAssoc(ids::AssocId(it.bits()), count), &l));
            }
        }
        let mut autos: Vec<TraitId> = autos.to_vec();
        autos.sort_by_key(|a| Door::auto_trait_order(g, ids::TraitId(a.bits())));
        parts.extend(autos.iter().map(|a| w.make(Kind::DynAuto(ids::TraitId(a.bits())), &[])));
        w.make(Kind::Dyn, &parts)
    }
}
