//! What is known of types, a row for each. Terms of the solver lead there by their number, without hashing.

use crate::ir::Ty;
use crate::target::{Callee, Refused, Target, no};
use derust_body::items::FnId;
use derust_body::types::Ty as Term;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RowId(u32);
impl RowId {
    const NOT_YET: RowId = RowId(u32::MAX);
    const LIFETIME: RowId = RowId(u32::MAX - 1);
}

/// How a value is held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// It has no content.
    Unit,
    One,
    /// A pointer with a length or a table.
    Two,
    /// Also what only an instance knows.
    Memory,
}
/// How a value in memory goes to a callee and back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Passing {
    ByAddress,
    Nothing,
    OneRegister,
    TwoRegisters,
    /// The instance says it.
    ByInstance,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Other,
    Pointer,
    /// `offset`: where the pointer is in it.
    Box {
        offset: u32,
        wide: bool,
    },
    Array,
    /// The length is a parameter, the type of `count`.
    OpenArray,
    Slice,
    /// Something else without a size, or a struct that ends in such.
    Unsized,
    Fields,
    Enum,
    FnName,
    FnPointer,
    Closure,
    Param,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Row {
    pub ty: Ty,
    pub form: Form,
    pub class: Class,
    /// Of a scalar: log2(size) | signed << 2 | 8, and 16 of a float.
    pub scalar: u8,
    pub passing: Passing,
    /// Offsets are known.
    pub laid: bool,
    pub packed: bool,
    /// It may have to be dropped.
    pub drops: bool,
    /// Elements of an array, variants of an enum.
    pub count: u32,
}

/// By what one sees that an enum is of a variant: the scalar at an offset, of a kind, is one of so many from a value
/// on, or none of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tells {
    Always,
    Never,
    In { value: i64, count: u32 },
    NotIn { value: i64, count: u32 },
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Variant {
    /// As `ISVAR` names it.
    pub number: u32,
    pub tells: Tells,
    /// Where the scalar is, and its kind.
    pub at: u32,
    pub kind: u8,
    /// What is written there to make it this one.
    pub writes: Option<i64>,
}

struct Kept {
    row: Row,
    inner: RowId,
    /// By variant, where its fields begin; 0 for others. Empty: not asked yet.
    fields: Vec<u32>,
    variants: Vec<Variant>,
}
#[derive(Clone, Copy)]
struct KeptField {
    ty: Ty,
    row: RowId,
    number: u32,
    offset: u32,
}
/// A field, as places need it.
#[derive(Clone, Copy)]
pub struct Part {
    pub row: RowId,
    pub number: u32,
    pub offset: u32,
}

/// One for a thread, for as long as the numbers of types and items stay the same.
#[derive(Default)]
pub struct Rows {
    /// By the parameters of the item, as the same term means another type in another item; by term.
    of_items: FxHashMap<Box<[u8]>, usize>,
    by_term: Vec<Vec<RowId>>,
    params: Vec<u8>,
    /// Which of `by_term` is that of the body.
    now: usize,
    by_ty: FxHashMap<Ty, RowId>,
    rows: Vec<Kept>,
    fields: Vec<KeptField>,
    callees: Vec<Option<Callee>>,
}

impl Rows {
    /// The next body has these parameters.
    pub fn begin(&mut self, params: &[u8]) {
        if self.params == params && !self.by_term.is_empty() {
            return;
        }
        self.params = params.to_vec();
        // Lifetimes alone change nothing, so most items share one table.
        let key: &[u8] = if params.iter().all(|kind| *kind == b'r') { &[] } else { params };
        self.now = match self.of_items.get(key) {
            Some(now) => *now,
            None => {
                self.by_term.push(Vec::new());
                self.of_items.insert(key.into(), self.by_term.len() - 1);
                self.by_term.len() - 1
            }
        };
    }
    #[inline]
    pub fn row(&self, id: RowId) -> &Row {
        &self.rows[id.0 as usize].row
    }
    /// The row of a term that is a type.
    #[inline]
    pub fn of(&mut self, target: &mut impl Target, term: Term) -> Result<RowId, Box<Refused>> {
        match self.by_term[self.now].get(term.0 as usize) {
            Some(row) if row.0 < RowId::LIFETIME.0 => Ok(*row),
            _ => Ok(self.find(target, term)?.ok_or(Refused::Broken("a lifetime for a type"))?),
        }
    }
    /// `None`: it is a lifetime.
    #[inline]
    pub fn of_argument(&mut self, target: &mut impl Target, term: Term) -> Result<Option<RowId>, Box<Refused>> {
        match self.by_term[self.now].get(term.0 as usize) {
            Some(row) if row.0 < RowId::LIFETIME.0 => Ok(Some(*row)),
            _ => self.find(target, term),
        }
    }
    #[cold]
    fn find(&mut self, target: &mut impl Target, term: Term) -> Result<Option<RowId>, Box<Refused>> {
        if term.is_local() {
            return no(Refused::Broken("a type that is open"));
        }
        let at = term.0 as usize;
        let table = &mut self.by_term[self.now];
        if table.len() <= at {
            table.resize((at + 1).next_multiple_of(1 << 10), RowId::NOT_YET);
        }
        if table[at] == RowId::LIFETIME {
            return Ok(None);
        }
        let ty = target.ty(term, &self.params)?;
        let row = match ty {
            Some(ty) => self.of_ty(target, ty)?,
            None => RowId::LIFETIME,
        };
        self.by_term[self.now][at] = row;
        Ok(ty.map(|_| row))
    }
    pub fn of_ty(&mut self, target: &mut impl Target, ty: Ty) -> Result<RowId, Box<Refused>> {
        if let Some(row) = self.by_ty.get(&ty) {
            return Ok(*row);
        }
        let row = target.row(ty)?;
        let id = RowId(self.rows.len() as u32);
        self.rows.push(Kept { row, inner: RowId::NOT_YET, fields: Vec::new(), variants: Vec::new() });
        self.by_ty.insert(ty, id);
        Ok(id)
    }
    /// What a pointer, box, array or slice leads to.
    #[inline]
    pub fn inner(&mut self, target: &mut impl Target, id: RowId) -> Result<RowId, Box<Refused>> {
        let kept = &self.rows[id.0 as usize];
        if kept.inner != RowId::NOT_YET {
            return Ok(kept.inner);
        }
        let ty = target.inner(kept.row.ty)?;
        let inner = self.of_ty(target, ty)?;
        self.rows[id.0 as usize].inner = inner;
        Ok(inner)
    }
    #[inline]
    pub fn field(&mut self, target: &mut impl Target, id: RowId, variant: u32, n: u32) -> Result<Part, Box<Refused>> {
        let kept = &self.rows[id.0 as usize];
        let first = match kept.fields.get(variant as usize) {
            Some(first) if *first != u32::MAX => *first,
            _ => self.find_fields(target, id, variant)?,
        };
        let at = (first + n) as usize;
        let KeptField { ty, row, number, offset } =
            *self.fields.get(at).ok_or(Refused::Broken("a field that is not there"))?;
        if row != RowId::NOT_YET {
            return Ok(Part { row, number, offset });
        }
        let row = self.of_ty(target, ty)?;
        self.fields[at].row = row;
        Ok(Part { row, number, offset })
    }
    #[cold]
    fn find_fields(&mut self, target: &mut impl Target, id: RowId, variant: u32) -> Result<u32, Box<Refused>> {
        let list = target.fields(self.row(id).ty, variant)?;
        let first = self.fields.len() as u32;
        self.fields.extend(list.into_iter().map(|field| KeptField {
            ty: field.ty,
            row: RowId::NOT_YET,
            number: field.number,
            offset: field.offset,
        }));
        let fields = &mut self.rows[id.0 as usize].fields;
        if fields.len() <= variant as usize {
            fields.resize(variant as usize + 1, u32::MAX);
        }
        fields[variant as usize] = first;
        Ok(first)
    }
    #[inline]
    pub fn variant(&mut self, target: &mut impl Target, id: RowId, n: u32) -> Result<Variant, Box<Refused>> {
        let kept = &mut self.rows[id.0 as usize];
        if kept.variants.is_empty() {
            kept.variants = target.variants(kept.row.ty)?;
        }
        Ok(kept.variants.get(n as usize).copied().ok_or(Refused::Broken("a variant that is not there"))?)
    }
    #[inline]
    pub fn callee(&mut self, target: &mut impl Target, id: FnId) -> Result<Callee, Box<Refused>> {
        if let Some(Some(callee)) = self.callees.get(id.index()) {
            return Ok(*callee);
        }
        let callee = target.callee(id)?;
        if self.callees.len() <= id.index() {
            self.callees.resize(id.index() + 1, None);
        }
        self.callees[id.index()] = Some(callee);
        Ok(callee)
    }
}
