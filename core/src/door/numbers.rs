//! Items as the new parts number them: by today's rows. What has no row there gets the number of another row, with a
//! mark in the upper bits, which no row has.
use super::*;

const _: () = assert!(crate::shared::ITEMS <= 1 << MARK);
const MARK: u32 = 29;
/// There are fewer marks than this.
pub const MARKS: usize = 1 << (32 - MARK);

/// Where names are looked up.
pub enum ScopeRow {
    Body(bi::BodyId),
    /// A block with items, by the module of these.
    Block(ModId),
    /// The text of a declaration, by its place in `Answers::declarations`.
    Declaration(u32),
    /// What a `macro` has written, by its module or that of the items which it has named itself.
    Module(ModId),
}
pub fn scope_row(id: bi::ScopeId) -> ScopeRow {
    let Marked { mark, row } = Marked::new(id.0);
    match mark {
        2 => ScopeRow::Block(ModId::at(row)),
        3 => ScopeRow::Module(ModId::at(row)),
        4 => ScopeRow::Declaration(row),
        _ => ScopeRow::Body(bi::BodyId(id.0)),
    }
}
pub fn scope_of_block(block: ModId) -> bi::ScopeId {
    bi::ScopeId(marked(2, block.bits()))
}
pub fn scope_of_declaration(row: u32) -> bi::ScopeId {
    bi::ScopeId(marked(4, row))
}
pub fn scope_of_module(module: ModId) -> bi::ScopeId {
    bi::ScopeId(marked(3, module.bits()))
}

/// Which row a fn stands for.
pub enum FnRow {
    Fn(FnId),
    /// The constructor of a tuple struct or a variant.
    Constructor(AdtId, Option<VariantId>),
}
/// Which row an impl stands for. Today's rows don't say which fns and constants share an impl without a trait, so each
/// of these has one of its own.
pub enum ImplRow {
    OfTrait(TImplId),
    OfFn(FnId),
    OfConst(ConstId),
    /// `#[derive(Copy)]` and `#[derive(Clone)]`, which have no impl.
    Derived(AdtId, TraitId),
}

/// What has a body: its number is that of the scope in which names in it are looked up, too.
pub enum BodyRow {
    Fn(FnId),
    /// The expression of a constant, static, length and the like, by its place in `Answers::constants`.
    Constant(u32),
}
pub fn body_row(id: bi::BodyId) -> BodyRow {
    let Marked { mark, row } = Marked::new(id.0);
    match mark {
        0 => BodyRow::Fn(FnId::at(row)),
        1 => BodyRow::Constant(row),
        _ => unreachable!("a body has no such number"),
    }
}
pub fn of_constant(row: u32) -> bi::BodyId {
    bi::BodyId(marked(1, row))
}

fn marked(mark: u32, row: u32) -> u32 {
    mark << MARK | row
}
/// A number taken apart again.
pub struct Marked {
    pub mark: u32,
    pub row: u32,
}
impl Marked {
    #[inline]
    pub fn new(number: u32) -> Marked {
        Marked { mark: number >> MARK, row: number & (1 << MARK) - 1 }
    }
}
pub fn of_struct(a: AdtId) -> ids::FnId {
    ids::FnId(marked(1, a.bits()))
}
pub fn of_variant(v: VariantId) -> ids::FnId {
    ids::FnId(marked(2, v.bits()))
}
/// A coroutine of which only the row is there, as it is one of another crate. Others are counted when they are read.
pub fn of_row_of_coroutine(c: CloId) -> ids::CoroutineId {
    ids::CoroutineId(marked(1, c.bits()))
}
pub fn row_of_coroutine(id: ids::CoroutineId) -> Option<CloId> {
    row_of_closure(ids::ClosureId(id.0))
}
/// The same for closures, which have their numbers from the same row.
pub fn of_row_of_closure(c: CloId) -> ids::ClosureId {
    ids::ClosureId(marked(1, c.bits()))
}
pub fn row_of_closure(id: ids::ClosureId) -> Option<CloId> {
    let Marked { mark, row } = Marked::new(id.0);
    (mark == 1).then(|| CloId::at(row))
}
pub fn impl_of_fn(f: FnId) -> ids::ImplId {
    ids::ImplId(marked(1, f.bits()))
}
pub fn impl_of_const(c: ConstId) -> ids::ImplId {
    ids::ImplId(marked(2, c.bits()))
}
pub fn derived_impl(a: AdtId, tr: TraitId) -> ids::ImplId {
    const _: () = assert!(COPY.bits() < 2 && CLONE.bits() < 2);
    ids::ImplId(marked(3, 2 * a.bits() + tr.bits()))
}

impl G {
    pub fn fn_row(&self, id: ids::FnId) -> FnRow {
        let Marked { mark, row } = Marked::new(id.0);
        match mark {
            0 => FnRow::Fn(FnId::at(row)),
            1 => FnRow::Constructor(AdtId::at(row), None),
            _ => {
                let v = VariantId::at(row);
                FnRow::Constructor(self.variants[v].adt, Some(v))
            }
        }
    }
    /// The number of a constructor.
    pub fn constructor(&self, x: Def) -> ids::FnId {
        if dk(x) == d::VARIANT {
            of_variant(VariantId::of(x))
        } else {
            of_struct(AdtId::at(di(x) as u32))
        }
    }
}
pub fn impl_row(id: ids::ImplId) -> ImplRow {
    let Marked { mark, row } = Marked::new(id.0);
    match mark {
        0 => ImplRow::OfTrait(TImplId::at(row)),
        1 => ImplRow::OfFn(FnId::at(row)),
        2 => ImplRow::OfConst(ConstId::at(row)),
        _ => ImplRow::Derived(AdtId::at(row / 2), TraitId::at(row % 2)),
    }
}
/// That of the library, for impls. A body of another crate that is read once more here must not see what that crate
/// can't: with `impl Borrow<BStr> for [u8]` a type may stay open that was told before.
pub const LIBRARY: ids::CrateId = ids::CrateId(2);
/// The same for crate `n` of `G::crates`.
pub fn other_crate(n: usize) -> ids::CrateId {
    ids::CrateId(3 + n as u32)
}
/// Beside that all other crates count as one: the solver only asks whether something is of this crate.
pub fn crate_number(is_own: bool) -> ids::CrateId {
    ids::CrateId(is_own as u32)
}
