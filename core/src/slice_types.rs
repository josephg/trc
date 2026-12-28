//! Types of the new solver as today's: what step 2 of `designs/CORE.md`, `core/lower` and the seam all need.
//!
//! A term says which items it names by the solver's numbers. Which of today's rows these are, and what closures and
//! associated types are, is asked through `Items`; nothing else here depends on where the terms come from.
use crate::glob::*;
use crate::types::*;
use derust_run_world::solver::ids;
use derust_run_world::solver::items::ParamKind;
use derust_run_world::solver::term::{Global, Kind, Mutability, Primitive, Term};
use std::collections::HashMap;

/// Why something can't be translated.
pub type Res<T> = Result<T, String>;

/// Today's rows for the items that a term names. Type arguments come without lifetimes, in the order of the
/// declaration, those of an impl or trait first.
pub trait Items {
    fn g(&self) -> &G;
    fn adt(&mut self, id: ids::AdtId) -> Res<AdtId>;
    fn func(&mut self, id: ids::FnId, args: Vec<Ty>) -> Res<(FnId, Vec<Ty>)>;
    fn closure(&mut self, id: ids::ClosureId) -> Res<Ty>;
    /// `<args[0] as Trait<args[1..]>>::Name`, as far as it can be worked out.
    fn assoc(&mut self, id: ids::AssocId, args: &[Ty]) -> Res<Ty>;
    /// What `impl Trait` in the result of a fn stands for.
    fn opaque(&mut self, id: ids::OpaqueId, args: &[Ty]) -> Res<Ty>;
    /// A `dyn` type, which today's tables have to know already.
    fn dyn_(&mut self, term: Term) -> Res<Ty>;
}

/// The parameters of an item: the solver numbers lifetimes too, today's types do not.
#[derive(Clone, Default)]
pub struct Params(Vec<Option<u32>>);
impl Params {
    pub fn of(kinds: &[ParamKind]) -> Params {
        let mut next = 0;
        Params(
            kinds
                .iter()
                .map(|k| {
                    (*k != ParamKind::Lifetime).then(|| {
                        next += 1;
                        next - 1
                    })
                })
                .collect(),
        )
    }
    fn get(&self, n: u32) -> Res<Ty> {
        match self.0.get(n as usize) {
            Some(Some(n)) => Ok(Ty::param(*n)),
            _ => Err(format!("parameter {n} of an item with {}", self.0.len())),
        }
    }
}

/// Terms within one item, and what they came to.
pub struct Types<'w> {
    terms: &'w Global,
    params: Params,
    known: HashMap<Term, Ty>,
}
impl<'w> Types<'w> {
    pub fn new(terms: &'w Global, params: Params) -> Self {
        Types { terms, params, known: HashMap::new() }
    }
    pub fn of(&mut self, items: &mut dyn Items, term: Term) -> Res<Ty> {
        if let Some(ty) = self.known.get(&term) {
            return Ok(*ty);
        }
        if term.is_local() {
            return Err("a type that is open".into());
        }
        let ty = self.translate(items, term)?;
        self.known.insert(term, ty);
        Ok(ty)
    }
    /// Those that are no lifetimes.
    pub fn args(&mut self, items: &mut dyn Items, terms: &[Term]) -> Res<Vec<Ty>> {
        let is_type = |t: &&Term| t.is_local() || !self.terms.kind(**t).is_lifetime();
        let terms: Vec<Term> = terms.iter().filter(is_type).copied().collect();
        terms.into_iter().map(|t| self.of(items, t)).collect()
    }
    fn translate(&mut self, items: &mut dyn Items, term: Term) -> Res<Ty> {
        let terms = self.terms;
        let kids = terms.children(term);
        Ok(match terms.kind(term) {
            Kind::Primitive(p) => plain(p),
            Kind::Param(n) => self.params.get(n)?,
            Kind::Tuple => {
                let list = self.args(items, kids)?;
                tuple(items.g(), &list)
            }
            Kind::Array => {
                let (of, len) = (self.of(items, kids[0])?, self.of(items, kids[1])?);
                items.g().array(of, len)
            }
            Kind::Slice => {
                let of = self.of(items, kids[0])?;
                items.g().intern(Tk::Slice(of))
            }
            Kind::Ref(how) => {
                let to = self.of(items, kids[1])?;
                items.g().ptr_to(to, if how == Mutability::Mut { MUTREF } else { REF })
            }
            Kind::Pointer(how) => {
                let to = self.of(items, kids[0])?;
                items.g().ptr_to(to, if how == Mutability::Mut { MPTR } else { CPTR })
            }
            Kind::Adt(id) => {
                let list = self.args(items, kids)?;
                let id = items.adt(id)?;
                let g = items.g();
                let np = g.adts[id].np as usize;
                if np != list.len() {
                    return Err(format!("a type with {np} parameters and {} arguments", list.len()));
                }
                if list.is_empty() { g.adts[id].ty } else { g.intern_app(id, &list) }
            }
            Kind::Function(id) => {
                let list = self.args(items, kids)?;
                let (id, list) = items.func(id, list)?;
                let g = items.g();
                g.intern(Tk::FnDef(id, tuple(g, &list)))
            }
            Kind::FnPointer(how, _) => {
                let mut list = self.args(items, kids)?;
                if how.variadic {
                    return Err("a pointer to a variadic fn".into());
                }
                match &*terms.text_of(how.abi) {
                    "Rust" => {}
                    "C" => list.push(t::CABI),
                    other => return Err(format!("a pointer to an extern \"{other}\" fn")),
                }
                let g = items.g();
                g.intern(Tk::FnPtr(g.intern_tuple(&list), t::UNMARKED))
            }
            Kind::Closure(id) => items.closure(id)?,
            Kind::Assoc(id) => {
                let list = self.args(items, kids)?;
                items.assoc(id, &list)?
            }
            Kind::Opaque(id) => {
                let list = self.args(items, kids)?;
                items.opaque(id, &list)?
            }
            Kind::Value(text) => {
                let of = self.of(items, kids[0])?;
                let text = terms.text_of(text);
                constant(items.g(), of, &text)?
            }
            Kind::Dyn => items.dyn_(term)?,
            other => {
                let name = format!("{other:?}");
                return Err(format!("a type that is {}", name.split('(').next().unwrap_or("")));
            }
        })
    }
}

fn plain(p: Primitive) -> Ty {
    use Primitive::*;
    match p {
        Bool => t::BOOL,
        Char => t::CHAR,
        Str => t::STR,
        Never => t::NEVER,
        I8 => t::I8,
        I16 => t::I16,
        I32 => t::I32,
        I64 => t::I64,
        I128 => t::I128,
        Isize => t::ISIZE,
        U8 => t::U8,
        U16 => t::U16,
        U32 => t::U32,
        U64 => t::U64,
        U128 => t::U128,
        Usize => t::USIZE,
        F16 => t::F16,
        F32 => t::F32,
        F64 => t::F64,
        F128 => t::F128,
    }
}

/// `()` is a type of its own.
pub fn tuple(g: &G, list: &[Ty]) -> Ty {
    if list.is_empty() { t::UNIT } else { g.intern_tuple(list) }
}

/// The value of a constant argument: its bits in base 16, and of how many bytes.
fn constant(g: &G, of: Ty, text: &str) -> Res<Ty> {
    let no = || format!("the constant argument {text}");
    let (bits, bytes) = text.split_once('/').ok_or_else(no)?;
    let (bits, bytes) = (u128::from_str_radix(bits, 16).map_err(|_| no())?, bytes.parse::<u32>().map_err(|_| no())?);
    if crate::fx::wide::is_wide(of) {
        return Ok(g.val128(of, bits));
    }
    let unused = 64 - 8 * bytes;
    Ok(g.val(of, if is_signed(of) { (bits as i64) << unused >> unused } else { bits as i64 }))
}
