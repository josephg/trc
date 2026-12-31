//! Types of the solver as layouts, instances and instructions want them: `Ty`. Free lifetimes are erased, closures
//! have the numbers of their rows, and associated types are what they stand for.
use super::*;
use derust_traits::term::Flags;
use rustc_hash::FxHashMap;

/// Why a term is no `Ty`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoType {
    /// It belongs to a body in which it stayed open.
    Open,
    /// Nobody has said which row this closure has.
    Closure,
    /// A type of another language, something that is no type at all.
    Kind,
}

/// Erases the types of one body. It keeps what terms came to.
pub struct Eraser<'g> {
    g: &'g G,
    /// The rows of its closures and coroutines.
    pub closures: FxHashMap<ids::ClosureId, CloId>,
    known: FxHashMap<Term, Ty>,
}
impl<'g> Eraser<'g> {
    pub fn new(g: &'g G) -> Self {
        Eraser { g, closures: FxHashMap::default(), known: FxHashMap::default() }
    }
    /// `settle` gets each associated type as it is written, and says what it is.
    pub fn of(&mut self, term: Term, settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        const CHANGES: Flags = Flags::NAMED.or(Flags::STATIC).or(Flags::PLACEHOLDER).or(Flags::CLOSURE).or(Flags::ASSOC);
        if term.is_local() {
            return Err(NoType::Open);
        }
        let w = &self.g.terms;
        if !w.has(term, CHANGES) {
            return Ok(Ty::known_erased(term));
        }
        if let Some(ty) = self.known.get(&term) {
            return Ok(*ty);
        }
        let ty = self.make(term, settle)?;
        self.known.insert(term, ty);
        Ok(ty)
    }
    pub fn all(&mut self, terms: &[Term], settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Vec<Ty>, NoType> {
        terms.iter().map(|t| self.of(*t, settle)).collect()
    }
    fn make(&mut self, term: Term, settle: &mut dyn FnMut(Ty) -> Ty) -> Result<Ty, NoType> {
        let w = &self.g.terms;
        let kind = match w.kind(term) {
            Kind::Named(_) | Kind::Static | Kind::Placeholder(_) => return Ok(t::ERASED),
            Kind::Closure(id) => Kind::Closure(self.row(id)?),
            Kind::AsyncClosure(id) => Kind::AsyncClosure(ids::AsyncClosureId(self.row(ids::ClosureId(id.0))?.0)),
            Kind::Coroutine(id) => Kind::Coroutine(ids::CoroutineId(self.row(ids::ClosureId(id.0))?.0)),
            Kind::Foreign(_) | Kind::Witness(_) | Kind::Other => return Err(NoType::Kind),
            kind => kind,
        };
        let children = self.all(w.children(term), settle)?;
        let ty = self.g.make(kind, &children);
        // What names a lifetime of something around it is told as a part of that.
        if !matches!(kind, Kind::Assoc(_)) || w.is_open(ty.term()) {
            return Ok(ty);
        }
        let ty = settle(ty);
        if ty.is_local() {
            return Err(NoType::Open);
        }
        Ok(ty)
    }
    /// The number that a closure has by its row.
    fn row(&self, id: ids::ClosureId) -> Result<ids::ClosureId, NoType> {
        if numbers::row_of_closure(id).is_some() {
            return Ok(id);
        }
        let row = self.closures.get(&id).ok_or(NoType::Closure)?;
        Ok(numbers::of_row_of_closure(*row))
    }
}

pub const FOREIGN: u8 = 1;
const UNSAFE: u8 = 2;
pub const VARIADIC: u8 = 4;
/// What a call of a fn pointer must know: the three above, and in the bits behind them the number of the ABI in `ABIS`.
pub fn marks_of(header: FnHeader) -> u8 {
    let foreign = crate::calls::ABIS
        .iter()
        .position(|known| *known == header.abi.name())
        .map_or(0, |n| FOREIGN | (n as u8) << 3);
    foreign | if header.safe { 0 } else { UNSAFE } | if header.variadic { VARIADIC } else { 0 }
}
/// The header of a fn itself.
pub fn header_of(fun: &Func) -> FnHeader {
    let abi = if fun.cabi { Abi::of(crate::calls::ABIS[fun.abi as usize]) } else { Abi::RUST };
    FnHeader { abi, safe: !fun.unsaf && !fun.feat, variadic: fun.vari }
}

impl G {
    /// The row of a closure that a finished type names.
    pub fn row_of_closure(&self, kind: Kind) -> Option<CloId> {
        let (Kind::Closure(ids::ClosureId(id))
        | Kind::AsyncClosure(ids::AsyncClosureId(id))
        | Kind::Coroutine(ids::CoroutineId(id))) = kind
        else {
            return None;
        };
        numbers::row_of_closure(ids::ClosureId(id))
    }
    pub fn fn_of_number(&self, id: ids::FnId) -> FnId {
        match self.fn_row(id) {
            FnRow::Fn(f) => f,
            FnRow::Constructor(a, None) => self.ctor_fn(mkdef(d::CTOR, a.bits())),
            FnRow::Constructor(_, Some(v)) => self.ctor_fn(v.def()),
        }
    }
    pub fn number_of_fn(&self, f: FnId) -> ids::FnId {
        match self.fns[f].constructs() {
            Some(x) => self.constructor(x),
            None => ids::FnId(f.bits()),
        }
    }
}
