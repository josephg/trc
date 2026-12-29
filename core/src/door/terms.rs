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
    pub(super) fn term(&self, ty: Ty) -> Term {
        let t = self.answers();
        if ty.is_param() && mods(ty) == 0 {
            return t.terms.make(Kind::Param(ty.param_number()), &[]);
        }
        *t.by_type.get(ty, || self.make_term(ty))
    }
    pub(super) fn terms_of(&self, l: &[Ty]) -> Vec<Term> {
        l.iter().map(|t| self.term(*t)).collect()
    }
    pub(super) fn make_term(&self, ty: Ty) -> Term {
        let w = &self.answers().terms;
        if mods(ty) != 0 {
            let (kind, to) = self.deref(ty);
            let to = self.term(to);
            return match kind {
                REF => w.make(Kind::Ref(Mutability::Not), &[w.erased(), to]),
                MUTREF => w.make(Kind::Ref(Mutability::Mut), &[w.erased(), to]),
                CPTR => w.make(Kind::Pointer(Mutability::Not), &[to]),
                _ => w.make(Kind::Pointer(Mutability::Mut), &[to]),
            };
        }
        if ty == t::UNIT {
            return w.unit();
        }
        match self.tys[ty] {
            Tk::Prim => match primitive(ty) {
                Some(p) => w.primitive(p),
                None => w.make(Kind::Other, &[]),
            },
            Tk::Struct(a) | Tk::Enum(a) => w.make(Kind::Adt(ids::AdtId(a.bits())), &[]),
            // A pattern type, which today's rows have as `Is<type, from, to>`.
            Tk::App(a, l)
                if self.is_lang(a, La::PATTERN)
                    && let [of, from, to] = *self.list(l)
                    && let (Some(from), Some(to)) = (self.wide_value(from), self.wide_value(to)) =>
            {
                w.make(Kind::Pattern(w.text(&format!("{from:x}-{to:x}"))), &[self.term(of)])
            }
            Tk::App(a, l) => w.make(Kind::Adt(ids::AdtId(a.bits())), &self.terms_of(self.list(l))),
            Tk::Tuple(l) => w.make(Kind::Tuple, &self.terms_of(self.list(l))),
            Tk::Array(of, n) => {
                let n = self.term(self.len_ty(n));
                w.make(Kind::Array, &[self.term(of), n])
            }
            Tk::Slice(of) => w.make(Kind::Slice, &[self.term(of)]),
            Tk::Ptr(to) => self.term(to),
            Tk::Param(n) => w.make(Kind::Param(n), &[]),
            Tk::Proj(it, args) if self.opaque(it) => {
                let l = if args == t::UNIT {
                    vec![]
                } else {
                    self.terms_of(self.tuple_of(args))
                };
                w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &l)
            }
            Tk::Proj(it, args) => {
                let l = self.proj_args(it, args);
                w.make(Kind::Assoc(ids::AssocId(it.bits())), &l)
            }
            Tk::FnDef(f, args) => {
                let id = match self.fns[f].constructs() {
                    Some(x) => self.constructor(x),
                    None => ids::FnId(f.bits()),
                };
                w.make(Kind::Function(id), &self.terms_of(self.tuple_of(args)))
            }
            Tk::FnPtr(l, _) => {
                let (params, ret, how) = self.ptr_sig(l);
                let mut l = self.terms_of(params);
                l.push(self.term(ret));
                w.make(Kind::FnPointer(header(w, how), 0), &l)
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
                let bits = self.wide_value(ty).unwrap_or(narrow);
                w.make(Kind::Value(w.text(&format!("{bits:x}/{size}"))), &[self.term(of)])
            }
            Tk::Dyn(d, l, _) => {
                let (tr, items, autos) = self.shape(d);
                let l = self.tuple_of(l);
                let (args, values) = l.split_at(l.len() - items.len());
                let mut parts = vec![w.erased()];
                if let Some(tr) = tr {
                    parts.push(w.make(Kind::DynTrait(ids::TraitId(tr.bits()), 0), &self.terms_of(args)));
                    for (it, value) in items.iter().zip(values) {
                        // The arguments of the trait that has the item, which may be one above.
                        let of = self.trait_of(*it);
                        let me = self.dyn_bounds(ty).iter().find(|b| b.tr == of).map(|b| b.args);
                        let mut l = me.map_or(vec![], |a| self.terms_of(&self.trargs(of, &a)[1..]));
                        l.push(self.term(*value));
                        parts.push(w.make(Kind::DynAssoc(ids::AssocId(it.bits()), 0), &l));
                    }
                }
                let mut autos: Vec<TraitId> = autos.to_vec();
                autos.sort_by_key(|a| Door::auto_trait_order(self, ids::TraitId(a.bits())));
                parts.extend(autos.iter().map(|a| w.make(Kind::DynAuto(ids::TraitId(a.bits())), &[])));
                w.make(Kind::Dyn, &parts)
            }
            Tk::Closure(..) => w.make(Kind::Other, &[]),
        }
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
        let (of, own) = self.own_split(it, args);
        let mut l = self.terms_of(self.trargs(self.trait_of(it), &of));
        let count = self.atys[it].np;
        if count != 0 {
            // The bounds of an `impl Trait` in the result of a trait's fn name it without the parameters of that fn:
            // they mean those of the declaration.
            let first = l.len() as u32;
            l.extend(self.terms_of(self.tuple_of(own)));
            l.extend((l.len() as u32 - first..count).map(|n| self.answers().terms.make(Kind::Param(first + n), &[])));
        }
        l
    }
    pub(super) fn identity(&self, n: u32) -> Vec<Term> {
        (0..n).map(|i| self.answers().terms.make(Kind::Param(i), &[])).collect()
    }
}
