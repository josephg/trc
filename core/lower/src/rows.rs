//! What is known of types, a row for each. Terms of the solver lead there by their number, without hashing.

use crate::ir::Ty;
use crate::target::{Callee, Field, Refused, Target, no};
use derust_body::items::FnId;
use derust_body::types::Ty as Term;
use derust_traits::items::ParamKind;
use rustc_hash::FxHashMap;
use std::num::NonZeroU32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RowId(NonZeroU32);
impl RowId {
    const LIFETIME: RowId = RowId(NonZeroU32::MAX);
    fn new(index: usize) -> RowId {
        RowId(NonZeroU32::MIN.saturating_add(index as u32))
    }
    #[inline]
    fn index(self) -> usize {
        self.0.get() as usize - 1
    }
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
    /// An integer of 128 bits.
    Wide {
        signed: bool,
    },
    /// `f16` or `f128`: routines compute with them.
    SoftFloat,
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
/// Why a type has no size: by what it ends in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tail {
    /// It has one.
    Sized,
    /// A slice or `str`: a pointer to it comes with a length.
    Slice,
    /// An object, and where the fields begin that end in it hangs on its table.
    Object,
    /// The instance says it, in the form of a body for arguments without a size. A pointer to it has one word or two,
    /// so it lies in memory; taken apart, the second word is 0 if it has only one.
    Open,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Row {
    pub ty: Ty,
    pub form: Form,
    pub class: Class,
    pub tail: Tail,
    /// Of a scalar: log2(size) | signed << 2 | 8, and 16 of a float.
    pub scalar: u8,
    pub passing: Passing,
    /// Offsets are known.
    pub laid: bool,
    pub packed: bool,
    /// It may have to be dropped.
    pub drops: bool,
    /// Elements of an array, variants of an enum, parts of a tuple, fields of a struct.
    pub count: u32,
}

/// By what one sees that an enum is of a variant: the scalar at an offset, of a kind, is one of so many from a value
/// on, or none of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tells {
    Always,
    Never,
    /// More than one scalar tells it: an instruction asks, and another one writes.
    Asked,
    In {
        value: i64,
        count: u32,
    },
    NotIn {
        value: i64,
        count: u32,
    },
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
    inner: Option<RowId>,
    /// Where its fields begin in `Rows::fields`; of an enum, where its variants do in `Rows::variants`.
    parts: Option<u32>,
}
#[derive(Clone, Copy)]
struct KeptVariant {
    variant: Variant,
    fields: Option<u32>,
}
#[derive(Clone, Copy)]
struct KeptField {
    ty: Ty,
    row: Option<RowId>,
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

const PAGE: usize = 1 << 7;
/// By the number of a term or fn. These numbers go over the whole project, and a crate names few of them, mostly
/// neighbours: so in pages that are made when they are needed.
struct Paged<X> {
    pages: Vec<Option<Box<[Option<X>; PAGE]>>>,
}
impl<X> Default for Paged<X> {
    fn default() -> Self {
        Paged { pages: Vec::new() }
    }
}
impl<X: Copy> Paged<X> {
    #[inline]
    fn get(&self, at: u32) -> Option<X> {
        let at = at as usize;
        self.pages.get(at / PAGE)?.as_ref()?[at % PAGE]
    }
    fn set(&mut self, at: u32, row: X) {
        let at = at as usize;
        if self.pages.len() <= at / PAGE {
            self.pages.resize_with(at / PAGE + 1, || None);
        }
        self.pages[at / PAGE].get_or_insert_with(|| Box::new([None; PAGE]))[at % PAGE] = Some(row);
    }
}

/// One for a thread, for as long as the numbers of types and items stay the same.
#[derive(Default)]
pub struct Rows {
    /// By the parameters of the item, as the same term means another type in another item; by term.
    of_items: FxHashMap<Box<[ParamKind]>, usize>,
    by_term: Vec<Paged<RowId>>,
    params: Vec<ParamKind>,
    /// Which of `by_term` is that of the body.
    now: usize,
    by_ty: FxHashMap<Ty, RowId>,
    rows: Vec<Kept>,
    fields: Vec<KeptField>,
    variants: Vec<KeptVariant>,
    /// For what `Target` tells of a type.
    told: Vec<Field>,
    callees: Paged<Callee>,
}

impl Rows {
    /// The next body has these parameters.
    pub fn begin(&mut self, params: &[ParamKind]) {
        if self.params == params && !self.by_term.is_empty() {
            return;
        }
        self.params.clear();
        self.params.extend_from_slice(params);
        // Lifetimes alone change nothing, so most items share one table.
        let key: &[ParamKind] = if params.iter().all(|kind| *kind == ParamKind::Lifetime) {
            &[]
        } else {
            params
        };
        self.now = match self.of_items.get(key) {
            Some(now) => *now,
            None => {
                self.by_term.push(Paged::default());
                self.of_items.insert(key.into(), self.by_term.len() - 1);
                self.by_term.len() - 1
            }
        };
    }
    /// How many types, lists of fields, enums, terms and fns it has asked for.
    pub fn asked(&self) -> [usize; 5] {
        let enums = self
            .rows
            .iter()
            .filter(|kept| kept.row.form == Form::Enum && kept.parts.is_some())
            .count();
        let structs = self
            .rows
            .iter()
            .filter(|kept| kept.row.form != Form::Enum && kept.parts.is_some())
            .count();
        let lists = structs + self.variants.iter().filter(|kept| kept.fields.is_some()).count();
        let terms = self
            .by_term
            .iter()
            .flat_map(|t| t.pages.iter().flatten())
            .flat_map(|page| page.iter())
            .flatten()
            .count();
        {
            let fns = self
                .callees
                .pages
                .iter()
                .flatten()
                .flat_map(|page| page.iter())
                .flatten()
                .count();
            [self.rows.len(), lists, enums, terms, fns]
        }
    }
    #[inline]
    pub fn row(&self, id: RowId) -> &Row {
        &self.rows[id.index()].row
    }
    /// The row of a term that is a type.
    #[inline]
    pub fn of(&mut self, target: &mut impl Target, term: Term) -> Result<RowId, Refused> {
        if term.is_local() {
            return no(Refused::NotAType);
        }
        match self.by_term[self.now].get(term.number()) {
            Some(row) if row != RowId::LIFETIME => Ok(row),
            _ => self.find(target, term)?.ok_or(Refused::NotAType),
        }
    }
    /// `None`: it is a lifetime.
    #[inline]
    pub fn of_argument(&mut self, target: &mut impl Target, term: Term) -> Result<Option<RowId>, Refused> {
        if term.is_local() {
            return no(Refused::NotAType);
        }
        match self.by_term[self.now].get(term.number()) {
            Some(row) => Ok(Some(row).filter(|row| *row != RowId::LIFETIME)),
            None => self.find(target, term),
        }
    }
    #[cold]
    fn find(&mut self, target: &mut impl Target, term: Term) -> Result<Option<RowId>, Refused> {
        let ty = target.ty(term, &self.params)?;
        let row = match ty {
            Some(ty) => self.of_ty(target, ty)?,
            None => RowId::LIFETIME,
        };
        self.by_term[self.now].set(term.number(), row);
        Ok(ty.map(|_| row))
    }
    pub fn of_ty(&mut self, target: &mut impl Target, ty: Ty) -> Result<RowId, Refused> {
        if let Some(row) = self.by_ty.get(&ty) {
            return Ok(*row);
        }
        let row = target.row(ty)?;
        let id = RowId::new(self.rows.len());
        self.rows.push(Kept { row, inner: None, parts: None });
        self.by_ty.insert(ty, id);
        Ok(id)
    }
    /// What a pointer, box, array or slice leads to.
    #[inline]
    pub fn inner(&mut self, target: &mut impl Target, id: RowId) -> Result<RowId, Refused> {
        let kept = &self.rows[id.index()];
        if let Some(inner) = kept.inner {
            return Ok(inner);
        }
        let ty = target.inner(kept.row.ty)?;
        let inner = self.of_ty(target, ty)?;
        self.rows[id.index()].inner = Some(inner);
        Ok(inner)
    }
    #[inline]
    pub fn field(&mut self, target: &mut impl Target, id: RowId, variant: u32, n: u32) -> Result<Part, Refused> {
        let kept = &self.rows[id.index()];
        let first = if kept.row.form == Form::Enum {
            let at = self.find_variant(target, id, variant)?;
            match self.variants[at].fields {
                Some(first) => first,
                None => {
                    let first = self.find_fields(target, id, variant)?;
                    self.variants[at].fields = Some(first);
                    first
                }
            }
        } else if let Some(first) = kept.parts {
            first
        } else {
            let first = self.find_fields(target, id, 0)?;
            self.rows[id.index()].parts = Some(first);
            first
        };
        let at = (first + n) as usize;
        let KeptField { ty, row, number, offset } = *self.fields.get(at).ok_or(Refused::NoSuchPart)?;
        if let Some(row) = row {
            return Ok(Part { row, number, offset });
        }
        let row = self.of_ty(target, ty)?;
        self.fields[at].row = Some(row);
        Ok(Part { row, number, offset })
    }
    #[cold]
    fn find_fields(&mut self, target: &mut impl Target, id: RowId, variant: u32) -> Result<u32, Refused> {
        self.told.clear();
        target.fields(self.row(id).ty, variant, &mut self.told)?;
        let first = self.fields.len() as u32;
        let kept = |field: &Field| KeptField { ty: field.ty, row: None, number: field.number, offset: field.offset };
        self.fields.extend(self.told.iter().map(kept));
        Ok(first)
    }
    #[inline]
    pub fn variant(&mut self, target: &mut impl Target, id: RowId, n: u32) -> Result<Variant, Refused> {
        let at = self.find_variant(target, id, n)?;
        Ok(self.variants[at].variant)
    }
    /// Where variant `n` stands in `variants`.
    #[inline]
    fn find_variant(&mut self, target: &mut impl Target, id: RowId, n: u32) -> Result<usize, Refused> {
        let kept = &self.rows[id.index()];
        if n >= kept.row.count {
            return Err(Refused::NoSuchPart);
        }
        let first = match kept.parts {
            Some(first) => first,
            None => {
                let list = target.variants(kept.row.ty)?;
                let first = self.variants.len() as u32;
                self.variants
                    .extend(list.into_iter().map(|variant| KeptVariant { variant, fields: None }));
                self.rows[id.index()].parts = Some(first);
                first
            }
        };
        Ok((first + n) as usize)
    }
    #[inline]
    pub fn callee(&mut self, target: &mut impl Target, id: FnId) -> Result<Callee, Refused> {
        if let Some(callee) = self.callees.get(id.0) {
            return Ok(callee);
        }
        let callee = target.callee(id)?;
        self.callees.set(id.0, callee);
        Ok(callee)
    }
}
