//! Types. A `Ty` is a number into a table; lifetimes are not part of it.

use crate::code::ClosureId;
use crate::world::{AdtId, FnId, TraitId, World};
use rustc_hash::FxHashMap;
use std::fmt::Write;

id!(
    /// Below `World::types().len()` it is a type of the tables, else one of the body: `own[ty - len]`.
    Ty,
    /// An associated type: its place in `World::assocs`.
    AssocId,
);

/// A run of types in the same table as the type that has it. Start and length; the start counts like `Ty` does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Tys {
    pub start: u32,
    pub len: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum IntTy { I8, I16, I32, I64, Isize, U8, U16, U32, U64, Usize }

impl IntTy {
    pub const ALL: [IntTy; 10] = {
        use IntTy::*;
        [I8, I16, I32, I64, Isize, U8, U16, U32, U64, Usize]
    };
    pub fn name(self) -> &'static str {
        ["i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize"][self as usize]
    }
    pub fn from_name(name: &str) -> Option<IntTy> {
        Self::ALL.into_iter().find(|ty| ty.name() == name)
    }
    pub fn bits(self) -> u32 {
        [8, 16, 32, 64, 64][self as usize % 5]
    }
    pub fn signed(self) -> bool {
        (self as usize) < 5
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TyKind {
    Bool,
    Char,
    Str,
    Never,
    Int(IntTy),
    Tuple(Tys),
    Array(Ty, u64),
    Slice(Ty),
    Ref { mutable: bool, to: Ty },
    Adt(AdtId, Tys),
    /// A type parameter by its number in `Generics`; in a trait `Self` is 0.
    Param(u32),
    /// The type of a function's name. All of its type arguments, those of its impl or trait first.
    FnDef(FnId, Tys),
    /// Parameters, then the result.
    FnPtr(Tys),
    /// A closure of this body.
    Closure(ClosureId),
    /// `dyn Trait<..>`; the arguments without `Self`.
    Dyn(TraitId, Tys),
    /// `<T as Trait<..>>::Name` that cannot be resolved, as `T` is a parameter. Arguments of the trait, `Self` first.
    Assoc(AssocId, Tys),
    /// The type of a wrong expression.
    Error,
    /// Free for a lab that uses this enum while it infers. Never in the tables, never in the output.
    Var(u32),
}

/// A table of types without duplicates. The one in `World` no longer changes when bodies are checked.
#[derive(Default)]
pub struct Types {
    kinds: Vec<TyKind>,
    lists: Vec<Ty>,
    numbers: FxHashMap<TyKind, Ty>,
    list_numbers: FxHashMap<Box<[Ty]>, Tys>,
}

impl Types {
    pub fn len(&self) -> usize {
        self.kinds.len()
    }
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }
    pub fn lists_len(&self) -> usize {
        self.lists.len()
    }
    pub fn kind(&self, ty: Ty) -> TyKind {
        self.kinds[ty.index()]
    }
    pub fn list(&self, tys: Tys) -> &[Ty] {
        &self.lists[tys.start as usize..][..tys.len as usize]
    }
    pub fn find(&self, kind: TyKind) -> Option<Ty> {
        self.numbers.get(&kind).copied()
    }
    pub fn find_list(&self, tys: &[Ty]) -> Option<Tys> {
        self.list_numbers.get(tys).copied()
    }
    pub(crate) fn add(&mut self, kind: TyKind) -> Ty {
        *self.numbers.entry(kind).or_insert_with(|| {
            self.kinds.push(kind);
            Ty::new(self.kinds.len() - 1)
        })
    }
    /// `ty` with `args` for its parameters.
    pub(crate) fn subst(&mut self, ty: Ty, args: &[Ty]) -> Ty {
        let kind = match self.kind(ty) {
            TyKind::Param(n) => return args[n as usize],
            TyKind::Tuple(tys) => TyKind::Tuple(self.subst_list(tys, args)),
            TyKind::Array(of, len) => TyKind::Array(self.subst(of, args), len),
            TyKind::Slice(of) => TyKind::Slice(self.subst(of, args)),
            TyKind::Ref { mutable, to } => TyKind::Ref { mutable, to: self.subst(to, args) },
            TyKind::Adt(adt, tys) => TyKind::Adt(adt, self.subst_list(tys, args)),
            TyKind::FnDef(f, tys) => TyKind::FnDef(f, self.subst_list(tys, args)),
            TyKind::FnPtr(tys) => TyKind::FnPtr(self.subst_list(tys, args)),
            TyKind::Dyn(of, tys) => TyKind::Dyn(of, self.subst_list(tys, args)),
            TyKind::Assoc(assoc, tys) => TyKind::Assoc(assoc, self.subst_list(tys, args)),
            _ => return ty,
        };
        self.add(kind)
    }
    pub(crate) fn subst_list(&mut self, tys: Tys, args: &[Ty]) -> Tys {
        let tys: Vec<Ty> = self.list(tys).to_vec().into_iter().map(|ty| self.subst(ty, args)).collect();
        self.add_list(&tys)
    }
    pub(crate) fn add_list(&mut self, tys: &[Ty]) -> Tys {
        if let Some(&found) = self.list_numbers.get(tys) {
            return found;
        }
        let list = Tys { start: self.lists.len() as u32, len: tys.len() as u32 };
        self.lists.extend(tys);
        self.list_numbers.insert(tys.into(), list);
        list
    }
}

/// The types that a body has beyond those of the tables, as part of the output. Duplicates are allowed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct OwnTypes {
    pub kinds: Vec<TyKind>,
    pub lists: Vec<Ty>,
}

/// Reads types of the tables and of one body.
#[derive(Clone, Copy)]
pub struct TypesOf<'a> {
    pub world: &'a World,
    pub own: &'a OwnTypes,
}

impl<'a> TypesOf<'a> {
    pub fn kind(self, ty: Ty) -> TyKind {
        let shared = self.world.types();
        match ty.index().checked_sub(shared.len()) {
            None => shared.kind(ty),
            Some(own) => self.own.kinds[own],
        }
    }
    pub fn list(self, tys: Tys) -> &'a [Ty] {
        let shared = self.world.types();
        match (tys.start as usize).checked_sub(shared.lists_len()) {
            // An empty list may start anywhere.
            None => shared.list(tys),
            Some(own) => &self.own.lists[own..][..tys.len as usize],
        }
    }

    /// As rustc prints it, but with the last part of each path only.
    /// `closure` says how a closure is named.
    pub fn show(self, ty: Ty, closure: &dyn Fn(ClosureId) -> String) -> String {
        let mut out = String::new();
        self.write(ty, closure, &mut out);
        out
    }

    pub fn show_all(self, tys: &[Ty], closure: &dyn Fn(ClosureId) -> String) -> String {
        tys.iter().map(|ty| self.show(*ty, closure)).collect::<Vec<_>>().join(", ")
    }

    fn write(self, ty: Ty, closure: &dyn Fn(ClosureId) -> String, out: &mut String) {
        let all = |tys: Tys| self.show_all(self.list(tys), closure);
        let args = |tys: Tys| if tys.len == 0 { String::new() } else { format!("<{}>", all(tys)) };
        let world = self.world;
        let _ = match self.kind(ty) {
            TyKind::Bool => write!(out, "bool"),
            TyKind::Char => write!(out, "char"),
            TyKind::Str => write!(out, "str"),
            TyKind::Never => write!(out, "!"),
            TyKind::Error => write!(out, "{{error}}"),
            TyKind::Var(n) => write!(out, "?{n}"),
            TyKind::Int(int) => write!(out, "{}", int.name()),
            TyKind::Tuple(tys) if tys.len == 1 => write!(out, "({},)", all(tys)),
            TyKind::Tuple(tys) => write!(out, "({})", all(tys)),
            TyKind::Array(of, len) => write!(out, "[{}; {len}]", self.show(of, closure)),
            TyKind::Slice(of) => write!(out, "[{}]", self.show(of, closure)),
            TyKind::Ref { mutable, to } => write!(out, "&{}{}", if mutable { "mut " } else { "" }, self.show(to, closure)),
            TyKind::Adt(adt, tys) => write!(out, "{}{}", world.text(world.adt(adt).name), args(tys)),
            TyKind::Param(n) => write!(out, "#{n}"),
            TyKind::FnDef(f, tys) => write!(out, "fn {}{}", world.fn_name(f), args(tys)),
            TyKind::FnPtr(tys) => {
                let (ret, params) = self.list(tys).split_last().expect("a function has a result");
                write!(out, "fn({}) -> {}", self.show_all(params, closure), self.show(*ret, closure))
            }
            TyKind::Closure(id) => write!(out, "{}", closure(id)),
            TyKind::Dyn(of, tys) => write!(out, "dyn {}{}", world.text(world.trait_(of).name), args(tys)),
            TyKind::Assoc(assoc, tys) => {
                let (self_ty, rest) = self.list(tys).split_first().expect("Self");
                let (of, name) = world.assoc(assoc);
                let rest = if rest.is_empty() { String::new() } else { format!("<{}>", self.show_all(rest, closure)) };
                write!(out, "<{} as {}{rest}>::{}", self.show(*self_ty, closure), world.text(world.trait_(of).name), world.text(name))
            }
        };
    }
}

/// What a parser of types needs of the table it writes to: that of the world, or a lab's own.
pub trait MakeTy {
    fn make(&mut self, kind: TyKind) -> Ty;
    fn make_list(&mut self, tys: &[Ty]) -> Tys;
    /// `_`, or arguments that were left out. `None` where a type must be written in full.
    fn hole(&mut self) -> Option<Ty>;
    /// `<ty as Trait<..>>::Name`, args with `Self` first. A lab resolves it, or waits.
    fn assoc(&mut self, world: &World, assoc: AssocId, args: Tys) -> Ty;
    /// `impl Trait` as the type of a parameter; and what it said of it.
    fn impl_trait(&mut self) -> Option<Ty> {
        None
    }
    fn also(&mut self, _: Vec<crate::world::Bound>) {}
    /// Where the types are that signatures name. Only the filling of the tables has them elsewhere.
    fn shared<'a>(&'a self, world: &'a World) -> &'a Types {
        world.types()
    }
}
