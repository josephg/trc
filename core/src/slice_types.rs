//! Types of the new solver as today's: what step 2 of `designs/CORE.md`, `core/lower` and the seam all need.
//!
//! A term says which items it names by the solver's numbers. Which of today's rows these are, and what closures and
//! associated types are, is asked through `Items`; nothing else here depends on where the terms come from.
use crate::glob::*;
use crate::types::*;
use derust_run_world::solver::term::{prim, Global, D, K, T};
use std::collections::HashMap;

/// Why something can't be translated.
pub type Res<T> = Result<T, String>;

/// Today's rows for the items that a term names. Type arguments come without lifetimes, in the order of the
/// declaration, those of an impl or trait first.
pub trait Items {
    fn g(&self) -> &G;
    fn adt(&mut self, id: D) -> Res<AdtId>;
    fn func(&mut self, id: D, args: Vec<Ty>) -> Res<(FnId, Vec<Ty>)>;
    fn closure(&mut self, id: D) -> Res<Ty>;
    /// `<args[0] as Trait<args[1..]>>::Name`, as far as it can be worked out.
    fn assoc(&mut self, id: D, args: &[Ty]) -> Res<Ty>;
    /// What `impl Trait` in the result of a fn stands for.
    fn opaque(&mut self, id: D, args: &[Ty]) -> Res<Ty>;
}

/// The parameters of an item: the solver numbers lifetimes too, today's types do not.
#[derive(Clone, Default)]
pub struct Params(Vec<Option<u32>>);
impl Params {
    /// `kinds`: `r`, `t` or `c` for each.
    pub fn of(kinds: &[u8]) -> Params {
        let mut next = 0;
        Params(
            kinds
                .iter()
                .map(|k| {
                    (*k != b'r').then(|| {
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

pub fn is_lifetime(k: K) -> bool {
    matches!(k, K::Erased | K::Static | K::Named(_) | K::LVar(_) | K::Bound(..) | K::Place(_))
}

/// Terms within one item, and what they came to.
pub struct Types<'w> {
    terms: &'w Global,
    params: Params,
    known: HashMap<T, Ty>,
}
impl<'w> Types<'w> {
    pub fn new(terms: &'w Global, params: Params) -> Self {
        Types { terms, params, known: HashMap::new() }
    }
    pub fn of(&mut self, items: &mut dyn Items, term: T) -> Res<Ty> {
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
    pub fn args(&mut self, items: &mut dyn Items, terms: &[T]) -> Res<Vec<Ty>> {
        let is_type = |t: &&T| t.is_local() || !is_lifetime(self.terms.node(**t).k);
        let terms: Vec<T> = terms.iter().filter(is_type).copied().collect();
        terms.into_iter().map(|t| self.of(items, t)).collect()
    }
    fn translate(&mut self, items: &mut dyn Items, term: T) -> Res<Ty> {
        let terms = self.terms;
        let node = terms.node(term);
        let kids = &node.kids[..];
        Ok(match node.k {
            K::Prim(p) => plain(p),
            K::Param(n) => self.params.get(n)?,
            K::Tuple => {
                let list = self.args(items, kids)?;
                tuple(items.g(), &list)
            }
            K::Array => {
                let (of, len) = (self.of(items, kids[0])?, self.of(items, kids[1])?);
                items.g().array(of, len)
            }
            K::Slice => {
                let of = self.of(items, kids[0])?;
                items.g().intern(Tk::Slice(of))
            }
            K::Ref(mutable) => {
                let to = self.of(items, kids[1])?;
                items.g().ptr_to(to, if mutable { MUTREF } else { REF })
            }
            K::Ptr(mutable) => {
                let to = self.of(items, kids[0])?;
                items.g().ptr_to(to, if mutable { MPTR } else { CPTR })
            }
            K::Adt(id) => {
                let list = self.args(items, kids)?;
                let id = items.adt(id)?;
                let g = items.g();
                let np = g.adts[id].np as usize;
                if np != list.len() {
                    return Err(format!("a type with {np} parameters and {} arguments", list.len()));
                }
                if list.is_empty() { g.adts[id].ty } else { g.intern_app(id, &list) }
            }
            K::FnDef(id) => {
                let list = self.args(items, kids)?;
                let (id, list) = items.func(id, list)?;
                let g = items.g();
                g.intern(Tk::FnDef(id, tuple(g, &list)))
            }
            K::FnPtr(how, _) => {
                let mut list = self.args(items, kids)?;
                let how = self.terms.texts.lock().expect("no thread died with it").1[how as usize].clone();
                let how: Vec<&str> = how.split(',').collect();
                if how[1] != "0" {
                    return Err("a pointer to a variadic fn".into());
                }
                match how[2] {
                    "Rust" => {}
                    "C" => list.push(t::CABI),
                    other => return Err(format!("a pointer to an extern \"{other}\" fn")),
                }
                let g = items.g();
                g.intern(Tk::FnPtr(g.intern_tuple(&list), t::UNMARKED))
            }
            K::Closure(id) => items.closure(id)?,
            K::Proj(id) => {
                let list = self.args(items, kids)?;
                items.assoc(id, &list)?
            }
            K::Opaque(id) => {
                let list = self.args(items, kids)?;
                items.opaque(id, &list)?
            }
            K::Value(text) => {
                let of = self.of(items, kids[0])?;
                let text = self.terms.texts.lock().expect("no thread died with it").1[text as usize].clone();
                constant(items.g(), of, &text)?
            }
            K::Dyn => return Err("dyn".into()),
            other => {
                let name = format!("{other:?}");
                return Err(format!("a type that is {}", name.split('(').next().unwrap_or("")));
            }
        })
    }
}

fn plain(p: u8) -> Ty {
    match p {
        0 => t::BOOL,
        1 => t::CHAR,
        prim::STR => t::STR,
        prim::NEVER => t::NEVER,
        16 => t::F16,
        17 => t::F32,
        18 => t::F64,
        19 => t::F128,
        // i8 to i128, isize, u8 to u128, usize
        p => [t::I8, t::I16, t::I32, t::I64, t::I128, t::ISIZE, t::U8, t::U16, t::U32, t::U64, t::U128, t::USIZE]
            [(p - prim::I8) as usize],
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
