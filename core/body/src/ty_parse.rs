//! Types as a body writes them. Signatures come from the tables.

use crate::door::{Defaults, Door, ObjectLifetime};
use crate::index::Tape;
use crate::items::{Def, Generics, ModuleId, ParamKind, ScopeId, Space, TraitId, Unnamed};
use crate::problem::{Missing, OfLifetime, Problem, Wrong};
use crate::solve::Solver;
use crate::token::{Kind, Literal, Symbol, Text, Tok, Toks};
use crate::told::{BESIDE, FOUND_OUT, LEFT_OUT};
use crate::types::{mutability, AssocId, IntTy, Ty, TyKind, Tys};
use derust_traits::items::Scheme;
use derust_traits::term::{Flags, FnHeader, Kind as TermKind};

#[path = "ty_parse/declared.rs"]
mod declared;
#[path = "ty_parse/pattern.rs"]
mod pattern;
pub use declared::{listed_params, Around, Declarations, Demands, Signed};

pub struct TyParser<'a, 'w, W> {
    pub sol: &'a mut Solver<'w, W>,
    pub scope: ScopeId,
    pub tape: &'a Tape,
    /// The next token.
    pub at: usize,
    /// The first half of the `>>` or `<<` at `at` is used up.
    pub half: bool,
    /// In an expression, what is left out altogether is not told by defaults.
    pub in_expr: bool,
    /// Lifetimes that a `for<..>` or a `fn` type around this has named, innermost last; and those left out in a `fn`
    /// type.
    binders: Vec<Binder>,
    /// The lifetime of an object here that says none: that of the reference around it, or what the parameter says for
    /// which it stands. rustc: `ObjectLifetimeDefault`.
    near: Option<Ty>,
    /// A variable for each thing that was left out, in order.
    pub holes: Vec<Ty>,
    /// The type is read as it is written: how many of the holes it has met. See `written`.
    is_written: Option<usize>,
    /// How many lifetimes that are left out have a number.
    left_out: u32,
    /// See `declaring`.
    in_declaration: bool,
    /// See `going_on`.
    goes_on: bool,
    /// The type to be read is an argument that is no more than a name.
    is_name_as_argument: bool,
    /// Both the lifetimes and the other arguments were too few or too many in the list that was just read.
    of_both: Option<Wrong>,
    /// In a declaration: the bounds that are known by now, as they are written.
    assumed: Vec<Ty>,
    /// Of `Trait<Name: Bound>` that was just read: the associated type, the arguments of its trait, and where its
    /// bounds begin.
    of_assocs: Vec<(AssocId, Vec<Ty>, usize)>,
    /// Each `impl Trait` of a declaration, and where its bounds begin.
    impls: Vec<(Ty, usize)>,
    /// `Self` in the trait of an impl: the type that was just read, which has its left out lifetimes from the outermost
    /// binder.
    of_header: Option<Ty>,
    /// An object that begins at the first of these tokens takes no `+` without brackets. The second is the `&` before it.
    alone: (usize, usize),
    /// In a declaration: what a lifetime is that is left out where no binder says it.
    unsaid: Unsaid,
    /// A path may not leave out its lifetimes altogether, but where a binder within the declaration takes them: in the
    /// header of an impl, and in the parameters of an `async fn`.
    shows_lifetimes: bool,
    /// In a result: where lifetimes are left out that no parameter tells.
    untold: Vec<u32>,
    /// The last name of the path whose arguments are read.
    owner: usize,
    /// In an alias: an `impl Trait` captures all lifetimes that there are.
    captures_all: bool,
    /// In the signature of a fn: how the lifetimes are written in it.
    spots: Option<Vec<Spot>>,
    in_result: bool,
    /// There are bounds with several lifetimes for the object that is read, and none tells its lifetime.
    near_is_unclear: bool,
}
/// How a lifetime is written in the signature of a fn, but not within a `Fn(..)` or a fn pointer there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot {
    /// The place in the text.
    pub at: u32,
    pub way: Way,
    /// A `late` lifetime is one that the outermost binder binds, by its number in the list that `signature` got.
    pub is: Ty,
    pub in_result: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// `Path` for `Path<'a>`
    Hidden,
    /// `&T`, `'_`
    Elided,
    Named,
}
/// See `TyParser::unsaid`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unsaid {
    /// An error.
    Wrong,
    /// The same in a bound of a list or a `where`, for which it has other words.
    WrongInBound,
    /// The same in an `impl Trait` in the parameters of a fn.
    WrongInArgument,
    /// `'static`, or something that is told elsewhere.
    Known,
}

type Res<T> = Result<T, Problem>;

/// So many binders further out. Whoever reads types of types that deep has no stack left long before.
fn outwards(binders: usize) -> u16 {
    u16::try_from(binders).expect("types are not nested that deep")
}
/// How many lifetimes a binder has of which these are the names or numbers: `counts_as_binder` has looked.
fn counted<T>(lifetimes: Vec<T>) -> u16 {
    u16::try_from(lifetimes.len()).expect("a binder with too many lifetimes is refused")
}
fn counts_as_binder(names: &[Symbol]) -> Res<()> {
    match u16::try_from(names.len()) {
        Ok(_) => Ok(()),
        Err(_) => Err(Missing::TooManyLifetimes.into()),
    }
}

/// A `for<..>`, or something that binds lifetimes without one.
struct Binder {
    of: BinderOf,
    /// Those with a name, and for each one left out a name that is none.
    names: Vec<Symbol>,
    elides: Elides,
    /// Those that the parameter which is read names, each once; when all are read, those of the only one that names some.
    inputs: Vec<u16>,
    /// The same of lifetimes that it does not bind.
    named: Vec<Ty>,
    /// The parameters before it that name some: how many, and the two lists of the first.
    before: (usize, Vec<u16>, Vec<Ty>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum BinderOf {
    /// The fn or impl itself.
    Item,
    Object,
    Other,
}
/// A lifetime that is left out in the text has this name.
const NAMELESS: Symbol = Symbol(u32::MAX);
/// What a lifetime means that is left out.
#[derive(Clone, Copy)]
enum Elides {
    /// What is around this says it.
    Around,
    /// In the parameters of a fn pointer or of `Fn(..)`: one more that is bound.
    New,
    /// In the result: the only one in the parameters.
    Input(Option<u16>),
    /// In the result of a method: that with which `self` is lent, which has a name.
    SelfLent(Ty),
}
impl Binder {
    fn new(names: Vec<Symbol>) -> Self {
        Binder { of: BinderOf::Other, names, elides: Elides::Around, inputs: Vec::new(), named: Vec::new(), before: Default::default() }
    }
    fn end_of_param(&mut self) {
        if !self.inputs.is_empty() || !self.named.is_empty() {
            let own = (std::mem::take(&mut self.inputs), std::mem::take(&mut self.named));
            if self.before.0 == 0 {
                (self.before.1, self.before.2) = own
            }
            self.before.0 += 1
        }
    }
    fn end_of_params(&mut self) {
        self.end_of_param();
        let (count, inputs, named) = std::mem::take(&mut self.before);
        // Of two nobody can tell, though they may name the same.
        if count > 1 {
            self.elides = Elides::Input(None);
            return;
        }
        (self.inputs, self.named) = (inputs, named);
        self.elides = Elides::Input(match self.inputs[..] {
            [only] if self.named.is_empty() => Some(only),
            _ => None,
        });
    }
}

/// How many arguments a list between `<` and `>` may have, and whether it may be left out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    /// All types and constants or none; its lifetimes are looked at where they are known.
    OfFn,
    /// `TyParser::fill_up` tells whether enough are there.
    OfType,
    OfTrait,
    /// All that an associated type has.
    OfItem,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Counts {
    lifetimes: usize,
    /// Types and constants.
    others: usize,
}
impl Counts {
    fn of(kinds: &[ParamKind]) -> Counts {
        let lifetimes = kinds.iter().filter(|kind| **kind == ParamKind::Lifetime).count();
        Counts { lifetimes, others: kinds.len() - lifetimes }
    }
}
impl Takes {
    /// Whether there may be so many lifetimes, and so many types and constants.
    fn allows(self, given: Counts, wanted: Counts) -> (bool, bool) {
        let lifetimes = match self {
            Takes::OfFn | Takes::OfTrait => true,
            Takes::OfType => given.lifetimes == 0 || given.lifetimes == wanted.lifetimes,
            Takes::OfItem => given.lifetimes == wanted.lifetimes,
        };
        let others = match self {
            Takes::OfFn => given.others == 0 || given.others == wanted.others,
            Takes::OfType | Takes::OfTrait => given.others <= wanted.others,
            Takes::OfItem => given.others == wanted.others,
        };
        (lifetimes, others)
    }
}

impl<'a, 'w, W: Door> TyParser<'a, 'w, W> {
    pub fn new(sol: &'a mut Solver<'w, W>, scope: ScopeId, tape: &'a Tape, at: u32) -> Self {
        TyParser {
            sol,
            scope,
            tape,
            at: at as usize,
            half: false,
            in_expr: false,
            binders: Vec::new(),
            near: None,
            holes: Vec::new(),
            is_written: None,
            left_out: 0,
            in_declaration: false,
            goes_on: false,
            is_name_as_argument: false,
            of_both: None,
            assumed: Vec::new(),
            of_assocs: Vec::new(),
            impls: Vec::new(),
            of_header: None,
            unsaid: Unsaid::Wrong,
            shows_lifetimes: false,
            untold: Vec::new(),
            owner: 0,
            captures_all: false,
            spots: None,
            in_result: false,
            near_is_unclear: false,
            alone: (usize::MAX, 0),
        }
    }
    /// Gives a type as it is written: with the lifetimes that have a name, and with associated types and aliases as
    /// they stand. Inference never sees such a type. It has been read before in the common way, and the variables for
    /// what is left out in it are those `holes`.
    pub fn written(self, holes: Vec<Ty>) -> Self {
        TyParser { holes, is_written: Some(0), ..self }
    }
    /// For something that is left out.
    fn hole(&mut self, param: ParamKind) -> Ty {
        if let Some(met) = &mut self.is_written {
            *met += 1;
            // Both readings meet the same ones.
            return self.holes.get(*met - 1).copied().unwrap_or(self.sol.ty.plain.error);
        }
        let hole = self.sol.ty.var_for(param);
        self.holes.push(hole);
        hole
    }
    /// A declared type for these arguments.
    fn declared(&mut self, ty: Scheme, args: &[Ty]) -> Ty {
        if self.is_written.is_some() {
            return self
                .sol
                .ty
                .a
                .instantiate(Scheme { erased: ty.written, written: ty.written }, args);
        }
        let has_bound = |arg: &Ty| matches!(self.sol.ty.a.terms.kind(*arg), TermKind::Bound(..));
        if ty.written != ty.erased && args.iter().any(has_bound) {
            // `for<'b> fn() -> Alias<'b>`: the erased form does not say where the lifetime goes.
            let written = Scheme { erased: ty.written, written: ty.written };
            let given = self.sol.ty.a.instantiate(written, args);
            let given = self.sol.ty.a.terms.erase(given);
            return self.sol.normal(given);
        }
        let args = self.sol.ty.make_list(args);
        self.sol.inst(ty.erased, args)
    }
    /// `<args[0] as Trait<..>>::Name`
    fn associated(&mut self, assoc: AssocId, args: Tys) -> Ty {
        if self.is_written.is_some() {
            return self.sol.ty.make(TyKind::Assoc(assoc, args));
        }
        self.sol.norm(assoc, args)
    }

    pub fn peek(&self) -> Kind {
        self.peek_at(0)
    }
    fn peek_at(&self, ahead: usize) -> Kind {
        self.tape.toks.kind(self.at + ahead)
    }
    pub fn eat(&mut self, kind: Kind) -> bool {
        let found = self.peek() == kind;
        self.at += usize::from(found);
        found
    }
    pub fn expect(&mut self, kind: Kind) -> Res<()> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.unexpected())
        }
    }
    /// What is wrong if something else should stand here.
    fn unexpected(&self) -> Problem {
        match self.peek() {
            // The type goes on, but nothing of that name was found in it.
            Kind::PathSep => Wrong::NoSuchAssocType.into(),
            _ => Wrong::Syntax.into(),
        }
    }
    pub fn ident(&mut self) -> Res<Symbol> {
        let sym = self.tape.toks.sym(self.at);
        self.expect(Kind::Ident)?;
        Ok(sym)
    }
    /// One `<`, also if it is the half of `<<`.
    fn open_angle(&mut self) -> bool {
        match self.peek() {
            Kind::Shl if !self.half => self.half = true,
            Kind::Shl | Kind::Lt => {
                self.half = false;
                self.at += 1;
            }
            _ => return false,
        }
        true
    }
    /// One `>`, also if it is the half of `>>`.
    pub fn close_angle(&mut self) -> Res<()> {
        match self.peek() {
            Kind::Shr if !self.half => self.half = true,
            Kind::Shr | Kind::Gt => {
                self.half = false;
                self.at += 1;
            }
            _ => return Err(self.unexpected()),
        }
        Ok(())
    }
    fn at_close_angle(&self) -> bool {
        matches!(self.peek(), Kind::Gt | Kind::Shr)
    }

    /// The lifetime here, or none: free ones are erased.
    fn lifetime(&mut self) -> Ty {
        let is_named = self.peek() == Kind::Lifetime && self.sol.door.text(self.tape.toks.sym(self.at)) != "'_";
        let is = self.lifetime_here();
        self.spot(self.at - 1, if is_named { Way::Named } else { Way::Elided }, is);
        is
    }
    /// Notes how it is written, if somebody wants to know.
    fn spot(&mut self, at: usize, way: Way, is: Ty) {
        let is_outermost = self.eliding().is_none_or(|(n, _)| n == 0);
        let Some(spots) = self.spots.as_mut().filter(|_| is_outermost) else { return };
        let depth = outwards(self.binders.len().saturating_sub(1));
        let is = match self.sol.ty.a.terms.kind(is) {
            TermKind::Bound(within, which) if within == depth && self.binders[0].of == BinderOf::Item => {
                self.sol.ty.mk(TermKind::Bound(0, which), &[])
            }
            // One of a `for<..>` in there.
            TermKind::Bound(..) => return,
            _ => is,
        };
        let new = Spot { at: self.tape.toks.at(at), way, is, in_result: self.in_result };
        if !spots.contains(&new) {
            spots.push(new)
        }
    }
    fn lifetime_here(&mut self) -> Ty {
        let erased = self.sol.ty.plain.erased;
        let name = if self.peek() == Kind::Lifetime {
            self.at += 1;
            let tok = self.tape.toks.tok(self.at - 1);
            Some(tok.sym)
        } else {
            None
        };
        if !self.sol.door.binds_lifetimes() {
            return erased;
        }
        let left_out = name.is_none_or(|n| self.sol.door.text(n) == "'_");
        if left_out && let Some(lifetime) = self.of_params().or(self.of_self()) {
            return lifetime;
        }
        let found = if left_out {
            self.elided()
        } else {
            name.and_then(|name| self.bound(name))
        };
        let at = self.at - 1;
        match found {
            Some((depth, i)) => self.sol.ty.mk(TermKind::Bound(depth, i), &[]),
            None => match name.filter(|_| !left_out) {
                Some(name) => match self.declared_lifetime(name) {
                    Some(lifetime) if self.is_written.is_some() => {
                        self.has_met(lifetime);
                        lifetime
                    }
                    Some(_) => erased,
                    None => {
                        self.wrong_lifetime(OfLifetime::NotDeclared(name), at);
                        erased
                    }
                },
                None => {
                    self.nobody_says(at, false);
                    self.numbered(LEFT_OUT)
                }
            },
        }
    }
    /// `'static`, or a lifetime that the item or one around it declares.
    fn declared_lifetime(&mut self, name: Symbol) -> Option<Ty> {
        if self.sol.door.text(name) == "'static" {
            return Some(self.sol.ty.mk(TermKind::Static, &[]));
        }
        match self.sol.door.name(self.scope, Space::Lifetimes, name) {
            Some(Def::Lifetime(lifetime)) => Some(lifetime),
            _ => None,
        }
    }
    /// Tells it of this token.
    fn wrong_lifetime(&mut self, wrong: OfLifetime, at: usize) {
        self.sol.error(wrong, self.tape.toks.at(at))
    }
    /// A lifetime is left out at this token, and no binder says what it is. `is_hidden`: a path does not show it.
    fn nobody_says(&mut self, at: usize, is_hidden: bool) {
        // A path with a list is told of there.
        let at = at + usize::from(is_hidden && self.tape.toks.kind(at + 1) == Kind::Lt);
        if matches!(self.eliding(), Some((_, Elides::Input(None)))) {
            return self.untold.push(self.tape.toks.at(at));
        }
        if !self.in_declaration || self.unsaid == Unsaid::Known {
            return;
        }
        let wrong = match self.tape.toks.kind(at) {
            _ if self.unsaid == Unsaid::WrongInArgument => OfLifetime::InArgument,
            _ if is_hidden || self.unsaid == Unsaid::Wrong => OfLifetime::LeftOut,
            Kind::Lifetime => OfLifetime::Placeholder,
            _ => OfLifetime::LeftOutOfRef,
        };
        self.wrong_lifetime(wrong, at)
    }
    /// The binder that says what a lifetime is that is left out here: its place among all.
    fn eliding(&self) -> Option<(usize, Elides)> {
        let n = self.binders.iter().rposition(|binder| !matches!(binder.elides, Elides::Around))?;
        Some((n, self.binders[n].elides))
    }
    /// The parameters of the fn name a lifetime of its impl or one that is no late one.
    fn has_met(&mut self, lifetime: Ty) {
        let says = |binder: &&mut Binder| !matches!(binder.elides, Elides::Around);
        if let Some(binder) = self.binders.iter_mut().rev().find(says)
            && matches!(binder.elides, Elides::New)
            && !binder.named.contains(&lifetime)
        {
            binder.named.push(lifetime)
        }
    }
    /// If that is the only lifetime in them, it is what the result leaves out.
    fn of_params(&mut self) -> Option<Ty> {
        let says = |(_, binder): &(u16, &Binder)| !matches!(binder.elides, Elides::Around);
        let (within, binder) = (0..).zip(self.binders.iter().rev()).find(says)?;
        match (&binder.elides, &binder.inputs[..], &binder.named[..]) {
            (Elides::Input(None), [], [only]) => Some(self.sol.ty.a.terms.inwards(*only, within)),
            _ => None,
        }
    }
    /// See `Elides::SelfLent`.
    fn of_self(&self) -> Option<Ty> {
        let says = |binder: &&Binder| !matches!(binder.elides, Elides::Around);
        match self.binders.iter().rev().find(says)?.elides {
            Elides::SelfLent(lifetime) => Some(lifetime),
            _ => None,
        }
    }
    /// The binder that says what a lifetime is that is left out here, how far outwards it is, and which of its
    /// lifetimes that is.
    fn elided(&mut self) -> Option<(u16, u16)> {
        let (depth, binder) = (0..)
            .zip(self.binders.iter_mut().rev())
            .find(|(_, binder)| !matches!(binder.elides, Elides::Around))?;
        let which = match binder.elides {
            Elides::Input(only) => only?,
            Elides::SelfLent(_) => return None,
            Elides::New | Elides::Around => {
                let new = binder.names.len();
                binder.names.push(NAMELESS);
                let Ok(new) = u16::try_from(new) else {
                    self.sol.error(Missing::TooManyLifetimes, self.tape.toks.at(self.at - 1));
                    return None;
                };
                binder.inputs.push(new);
                new
            }
        };
        Some((depth, which))
    }
    fn bound(&mut self, name: Symbol) -> Option<(u16, u16)> {
        let (depth, which) = (0..).zip(self.binders.iter().rev()).find_map(|(depth, binder)| {
            let which = binder.names.iter().rposition(|other| *other == name)?;
            Some((depth, u16::try_from(which).expect("`for_lifetimes` has counted them")))
        })?;
        // It is named in the parameters of the innermost fn pointer or `Fn(..)` alone, for which it may be one from
        // outside: `fn(&'a u8) -> &u8`.
        if let Some((n, Elides::New)) = self.eliding() {
            let within = outwards(self.binders.len() - 1 - n);
            if within == depth && !self.binders[n].inputs.contains(&which) {
                self.binders[n].inputs.push(which)
            } else if within < depth {
                let lifetime = self.sol.ty.mk(TermKind::Bound(depth - within, which), &[]);
                if !self.binders[n].named.contains(&lifetime) {
                    self.binders[n].named.push(lifetime)
                }
            }
        }
        Some((depth, which))
    }

    /// What is wrong with a type is noted with its place, and the reading goes on behind it.
    pub fn going_on(self) -> Self {
        TyParser { goes_on: true, ..self }
    }
    /// Notes what is wrong here, if the reading goes on then. Where something ends that is no Rust nobody can tell.
    fn note(&mut self, problem: Problem) -> Res<()> {
        match problem {
            Problem::Wrong(wrong) if self.goes_on && wrong != Wrong::Syntax => {
                let at = self.at.min(self.tape.toks.len().saturating_sub(2));
                let at = self.tape.toks.at(at);
                if let Some(wrong) = self.of_both.take() {
                    self.sol.error(wrong, at)
                }
                self.sol.error(wrong, at);
                Ok(())
            }
            other => Err(other),
        }
    }
    pub fn ty(&mut self) -> Res<Ty> {
        if !self.goes_on {
            return self.ty_or_wrong();
        }
        let (from, half, near, binders) = (self.at, self.half, self.near, self.binders.len());
        self.ty_or_wrong().or_else(|problem| {
            self.note(problem)?;
            (self.at, self.half, self.near) = (from, half, near);
            self.binders.truncate(binders);
            let has_bounds = matches!(self.peek(), Kind::Dyn | Kind::Impl);
            self.skip_one();
            while has_bounds && self.eat(Kind::Plus) {
                self.skip_one()
            }
            Ok(self.sol.ty.plain.error)
        })
    }
    fn ty_or_wrong(&mut self) -> Res<Ty> {
        match self.peek() {
            Kind::OpenNone => {
                self.at += 1;
                let ty = self.ty()?;
                self.expect(Kind::CloseNone)?;
                Ok(ty)
            }
            Kind::Underscore if self.in_declaration => Err(Wrong::PlaceholderInItem.into()),
            Kind::Underscore => {
                self.at += 1;
                Ok(self.hole(ParamKind::Type))
            }
            Kind::Not => {
                self.at += 1;
                Ok(self.sol.ty.plain.never)
            }
            Kind::And | Kind::AndAnd => self.ref_ty(),
            Kind::Star => {
                self.at += 1;
                let mutable = self.eat(Kind::Mut);
                if !mutable {
                    self.expect(Kind::Const)?
                }
                let to = self.ty()?;
                Ok(self.sol.ty.mk(TermKind::Pointer(mutability(mutable)), &[to]))
            }
            Kind::OpenParen => self.tuple_ty(),
            Kind::OpenBracket => {
                self.at += 1;
                let of = self.ty()?;
                let ty = if self.eat(Kind::Semi) {
                    let usize_ty = self.sol.ty.int(IntTy::Usize);
                    let len = self.constant(Some(usize_ty), Unnamed::Length)?;
                    self.sol.ty.mk(TermKind::Array, &[of, len])
                } else {
                    self.sol.ty.mk(TermKind::Slice, &[of])
                };
                self.expect(Kind::CloseBracket)?;
                Ok(ty)
            }
            Kind::For => {
                let start = self.at;
                let names = self.for_lifetimes()?;
                if !matches!(self.peek(), Kind::Fn | Kind::Unsafe | Kind::Extern) {
                    if self.is_bare_object(self.tape.toks.tok(start), start) {
                        self.at = start;
                        return self.dyn_ty();
                    }
                    return Err(Wrong::Syntax.into());
                }
                self.fn_ptr(names)
            }
            Kind::Fn | Kind::Unsafe | Kind::Extern => self.fn_ptr(Vec::new()),
            Kind::Dyn => self.dyn_ty(),
            Kind::PatternMark => self.pattern_ty(),
            Kind::Impl if self.in_declaration => self.impl_trait(),
            Kind::Lt | Kind::Shl => {
                let ty = match self.qualified()? {
                    (_, Some((of, args))) => {
                        self.expect(Kind::PathSep)?;
                        let name = self.ident()?;
                        self.assoc(of, &args, name)?
                    }
                    (ty, None) => ty,
                };
                self.assoc_after(ty)
            }
            Kind::SelfType | Kind::Ident | Kind::Crate | Kind::Super | Kind::SelfValue | Kind::PathSep => self.path(),
            _ => Err(Wrong::Syntax.into()),
        }
    }
    /// `&'a mut T`, `&&T`
    fn ref_ty(&mut self) -> Res<Ty> {
        let begins = self.at;
        let double = self.peek() == Kind::AndAnd;
        self.at += 1;
        let outer = if double { Some(self.lifetime_left_out(false)) } else { None };
        let life = self.lifetime();
        let mutable = self.eat(Kind::Mut);
        self.alone = (self.at, begins);
        // `&'a (dyn Trait)` lives for `'a`, too.
        let to = self.ty_near(Some(life))?;
        let ty = self.sol.ty.mk(TermKind::Ref(mutability(mutable)), &[life, to]);
        Ok(match outer {
            Some(life) => self.sol.ty.mk(TermKind::Ref(mutability(false)), &[life, ty]),
            None => ty,
        })
    }

    /// A type in which objects have this lifetime if they say none.
    fn ty_near(&mut self, near: Option<Ty>) -> Res<Ty> {
        let around = (self.near, std::mem::take(&mut self.near_is_unclear));
        self.near = near;
        let ty = self.ty();
        (self.near, self.near_is_unclear) = around;
        ty
    }
    /// Argument `n` of an item, of which those before it are known.
    fn arg_ty(&mut self, of: Defaults, n: usize, args: &[Ty]) -> Res<Ty> {
        let near = match self.sol.door.object_lifetime(of, n as u32) {
            Some(ObjectLifetime::Static) => Some(self.sol.ty.mk(TermKind::Static, &[])),
            Some(ObjectLifetime::Param(n)) => args.get(n as usize).copied(),
            Some(ObjectLifetime::Unclear) => return self.ty_unclear(),
            None => None,
        };
        self.ty_near(near)
    }

    /// A type for which nothing tells the lifetime of an object, if that says none.
    fn ty_unclear(&mut self) -> Res<Ty> {
        let around = (self.near.take(), std::mem::replace(&mut self.near_is_unclear, true));
        let ty = self.ty();
        (self.near, self.near_is_unclear) = around;
        ty
    }

    /// `(A, B)`, or `(A)`, which is `A`.
    fn tuple_ty(&mut self) -> Res<Ty> {
        self.at += 1;
        let mut tys = Vec::new();
        let mut comma = true;
        while self.peek() != Kind::CloseParen {
            tys.push(self.ty()?);
            comma = self.eat(Kind::Comma);
            if !comma {
                break;
            }
        }
        self.expect(Kind::CloseParen)?;
        if tys.len() == 1 && !comma {
            return Ok(tys[0]);
        }
        Ok(self.sol.ty.make_tuple(&tys))
    }

    fn may_begin_bound(&self) -> bool {
        use Kind::*;
        matches!(self.peek(), Ident | Lifetime | PathSep | Crate | Super | SelfValue | SelfType | OpenParen | For)
    }
    /// `dyn Trait<..> + Send + 'a`; until edition 2021 the `dyn` may be missing.
    fn dyn_ty(&mut self) -> Res<Ty> {
        let (start, has_word) = (self.at, self.peek() == Kind::Dyn);
        self.eat(Kind::Dyn);
        let mut parts = Vec::new();
        let mut autos = Vec::new();
        let mut lifetime = None;
        loop {
            let paren = self.eat(Kind::OpenParen);
            if self.peek() == Kind::Lifetime {
                let is_second = lifetime.replace(self.lifetime()).is_some();
                if is_second {
                    self.wrong_lifetime(OfLifetime::SeveralOfObject, self.at - 1)
                }
            } else {
                let names = self.for_lifetimes()?;
                self.binders.push(Binder { of: BinderOf::Object, ..Binder::new(names) });
                let mut read = self.trait_ref(None);
                // Whatever order they are written in, it is one type.
                if let Ok((.., assocs)) = &mut read {
                    assocs.sort_by_key(|assoc| assoc.0)
                }
                // All parts have the same lifetimes, counted from the arguments of the trait on.
                let mut all = Vec::new();
                if let Ok((_, args, assocs)) = &read {
                    all.extend_from_slice(args);
                    all.extend(assocs.iter().map(|assoc| assoc.2));
                    all.extend(assocs.iter().flat_map(|assoc| &assoc.1));
                }
                let count = self.end_binder(&mut all);
                let (of, mut args, mut assocs) = read?;
                let mut all = all.into_iter();
                args.iter_mut().zip(&mut all).for_each(|(to, ty)| *to = ty);
                assocs.iter_mut().zip(&mut all).for_each(|(assoc, ty)| assoc.2 = ty);
                assocs
                    .iter_mut()
                    .flat_map(|assoc| &mut assoc.1)
                    .zip(all)
                    .for_each(|(to, ty)| *to = ty);
                if self.sol.door.is_auto(of) {
                    autos.push(self.sol.ty.mk(TermKind::DynAuto(of), &[]))
                } else {
                    parts.push(self.sol.ty.mk(TermKind::DynTrait(of, count), &args[1..]));
                    for (assoc, trait_args, ty) in assocs {
                        // `dyn Of<Item = u8>` is the type `dyn Of` if the trait itself says so.
                        if let Some(told) = self.sol.door.told_by_bounds(of, assoc) {
                            let of_trait = self.sol.ty.make_list(&args);
                            let told = self.sol.plain_inst(told, of_trait);
                            // What `F::Item` is may not be asked while a declaration is read: it is taken for the same,
                            // so that the type is one wherever it is written.
                            if told == self.without_lifetimes(ty) || self.sol.ty.a.terms.has(told, Flags::ASSOC) {
                                continue;
                            }
                        }
                        let mut kids = trait_args[1..].to_vec();
                        kids.push(ty);
                        parts.push(self.sol.ty.mk(TermKind::DynAssoc(assoc, count), &kids));
                    }
                }
            }
            if paren {
                self.expect(Kind::CloseParen)?
            }
            if self.alone.0 == start && self.peek() == Kind::Plus {
                let (wrong, at) = match has_word {
                    true => (Wrong::AmbiguousPlus, start),
                    false => (Wrong::PlusBehindType, self.alone.1),
                };
                self.sol.error(wrong, self.tape.toks.at(at));
                self.alone.0 = usize::MAX;
            }
            // A `+` may stand at the end.
            if !self.eat(Kind::Plus) || !self.may_begin_bound() {
                break;
            }
        }
        let count = parts
            .iter()
            .filter(|part| matches!(self.sol.ty.a.terms.kind(**part), TermKind::DynTrait(..)))
            .count();
        if count > 1 {
            return Err(Wrong::SeveralTraitsInObject.into());
        }
        if count == 0 && autos.is_empty() {
            return Err(Wrong::NoTraitInObject.into());
        }
        // rustc's order: by the item's own hash; the tables' types have it so.
        autos.sort_by_key(|t| {
            if let TermKind::DynAuto(d) = self.sol.ty.a.terms.kind(*t) {
                self.sol.door.auto_trait_order(d)
            } else {
                0
            }
        });
        autos.dedup();
        let lifetime = match lifetime {
            Some(lifetime) => lifetime,
            None => self.lifetime_of_object(&parts, start),
        };
        let mut kids = vec![lifetime];
        kids.extend(parts);
        kids.extend(autos);
        Ok(self.sol.ty.mk(TermKind::Dyn, &kids))
    }

    /// The lifetime of an object that says none: what its trait demands, or what is around it says.
    /// `start`: its first token.
    fn lifetime_of_object(&mut self, parts: &[Ty], start: usize) -> Ty {
        if !self.sol.door.binds_lifetimes() {
            return self.sol.ty.plain.erased;
        }
        if let Some(main) = parts.first()
            && let TermKind::DynTrait(of, _) = self.sol.ty.a.terms.kind(*main)
        {
            match self.sol.door.object_lifetime(Defaults::Trait(of), 0) {
                Some(ObjectLifetime::Static) if self.is_written.is_some() => {
                    return self.sol.ty.mk(TermKind::Static, &[]);
                }
                Some(ObjectLifetime::Static) => return self.sol.ty.plain.erased,
                // One that a binder has bound says nothing here, as with rustc. The arguments are without `Self`.
                Some(ObjectLifetime::Param(n)) => {
                    let lifetime = self.sol.ty.a.terms.child(*main, n as usize - 1);
                    if !matches!(self.sol.ty.a.terms.kind(lifetime), TermKind::Bound(..) | TermKind::Erased) {
                        return lifetime;
                    }
                }
                Some(ObjectLifetime::Unclear) | None => {}
            }
        }
        if self.near_is_unclear && self.in_declaration {
            self.wrong_lifetime(OfLifetime::ObjectUnclear, start)
        }
        match self.near {
            Some(near) => match self.sol.ty.a.terms.kind(near) {
                TermKind::Placeholder(n @ LEFT_OUT..FOUND_OUT) => {
                    self.sol.ty.mk(TermKind::Placeholder(n - LEFT_OUT + BESIDE), &[])
                }
                _ => near,
            },
            None if self.in_declaration => self.sol.ty.mk(TermKind::Static, &[]),
            None => self.numbered(FOUND_OUT),
        }
    }
    /// `<T>` or `<T as Trait<..>>`, with the brackets.
    #[allow(clippy::type_complexity)]
    pub fn qualified(&mut self) -> Res<(Ty, Option<(TraitId, Vec<Ty>)>)> {
        self.open_angle();
        // An object here has its lifetime by the trait, not by what is around the path.
        let (start, met) = (self.at, self.is_written);
        let mut ty = self.ty_near(None)?;
        let of = if self.eat(Kind::As) {
            let (of, mut args, _) = self.trait_ref(Some(ty))?;
            if self.is_written.is_some()
                && let Some(ObjectLifetime::Param(n)) = self.sol.door.object_lifetime(Defaults::Trait(of), 0)
                && let Some(near) = args.get(n as usize).copied()
            {
                // `<dyn A as B<'a>>` where `trait B<'a>: 'a`: that is known only now.
                let (end, all) = (std::mem::replace(&mut self.at, start), std::mem::replace(&mut self.is_written, met));
                // `<T as B<'a>>::Error`: the end of the arguments is half of a sign.
                let half = std::mem::take(&mut self.half);
                ty = self.ty_near(Some(near))?;
                args[0] = ty;
                (self.at, self.is_written, self.half) = (end, all, half)
            }
            Some((of, args))
        } else {
            None
        };
        self.close_angle()?;
        Ok((ty, of))
    }
    /// A `for` ends, around these types: they come back with its lifetimes in the order in which they stand in them, so
    /// that two that differ in names are one. How many there are.
    fn end_binder(&mut self, tys: &mut [Ty]) -> u16 {
        self.binders.pop().expect("pushed");
        if self.sol.door.binds_lifetimes() {
            counted(self.sol.ty.a.terms.in_order(tys))
        } else {
            0
        }
    }
    /// `is_hidden`: a path does not show that there is one. Else it is the first `&` of `&&`.
    fn lifetime_left_out(&mut self, is_hidden: bool) -> Ty {
        let is = self.left_out_here(is_hidden);
        match is_hidden {
            true => self.spot(self.owner, Way::Hidden, is),
            false => self.spot(self.at - 1, Way::Elided, is),
        }
        is
    }
    fn left_out_here(&mut self, is_hidden: bool) -> Ty {
        if !self.sol.door.binds_lifetimes() {
            return self.sol.ty.plain.erased;
        }
        let at = if is_hidden { self.owner } else { self.at - 1 };
        // Within it a `Fn(..)` may hide some.
        let is_outermost = matches!(self.eliding(), None | Some((0, Elides::New)));
        if is_hidden && self.shows_lifetimes && is_outermost {
            self.wrong_lifetime(OfLifetime::Hidden, at)
        }
        if let Some(lifetime) = self.of_params().or(self.of_self()) {
            return lifetime;
        }
        match self.elided() {
            Some((depth, which)) => self.sol.ty.mk(TermKind::Bound(depth, which), &[]),
            None => {
                self.nobody_says(at, is_hidden);
                self.numbered(LEFT_OUT)
            }
        }
    }
    fn without_lifetimes(&mut self, ty: Ty) -> Ty {
        let erased = self.sol.ty.plain.erased;
        let terms = &mut self.sol.ty.a.terms;
        let ty = terms.map(ty, &mut |terms, t, _| match terms.kind(t) {
            TermKind::Placeholder(LEFT_OUT..) => Some(erased),
            _ => (!terms.has(t, Flags::PLACEHOLDER)).then_some(t),
        });
        terms.erase(ty)
    }
    /// A lifetime that a written type in a body doesn't say has a number, so that it is one and the same wherever an
    /// alias puts it, and in both places of `&dyn A`. `from`: `LEFT_OUT` or `FOUND_OUT`.
    fn numbered(&mut self, from: u32) -> Ty {
        if self.is_written.is_none() || self.in_declaration {
            return self.sol.ty.plain.erased;
        }
        self.left_out += 1;
        self.sol.ty.mk(TermKind::Placeholder(from + self.left_out - 1), &[])
    }

    fn fn_ptr(&mut self, names: Vec<Symbol>) -> Res<Ty> {
        let safe = !self.eat(Kind::Unsafe);
        let mut abi = "Rust".to_string();
        if self.eat(Kind::Extern) {
            abi = "C".into();
            if self.peek() == Kind::Str {
                if let Literal::Str(name) = &*self.sol.door.literal_there(self.tape.toks.sym(self.at)) {
                    abi = name.replace(' ', "_")
                }
                self.at += 1;
            }
        }
        self.expect(Kind::Fn)?;
        self.expect(Kind::OpenParen)?;
        self.binders.push(Binder { elides: Elides::New, ..Binder::new(names) });
        let mut variadic = false;
        let mut read = || -> Res<Vec<Ty>> {
            let mut tys = Vec::new();
            while self.peek() != Kind::CloseParen {
                if matches!(self.peek(), Kind::Ident | Kind::Underscore) && self.peek_at(1) == Kind::Colon {
                    self.at += 2
                }
                if self.eat(Kind::DotDotDot) {
                    variadic = true;
                    break;
                }
                tys.push(self.ty_near(None)?);
                self.binders.last_mut().expect("pushed").end_of_param();
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.expect(Kind::CloseParen)?;
            self.binders.last_mut().expect("pushed").end_of_params();
            let result_at = self.at + 1;
            let result = self.result()?;
            for name in self.only_in(&[result], &tys) {
                self.wrong_lifetime(OfLifetime::OnlyInResult(name), result_at)
            }
            tys.push(result);
            Ok(tys)
        };
        let mut tys = read();
        let count = self.end_binder(tys.as_deref_mut().unwrap_or_default());
        let header = FnHeader { abi: derust_traits::term::Abi::of(&abi), safe, variadic };
        Ok(self.sol.ty.mk(TermKind::FnPointer(header, count), &tys?))
    }

    /// `-> ty`, or `()`.
    pub fn result(&mut self) -> Res<Ty> {
        if self.eat(Kind::Arrow) {
            let around = std::mem::take(&mut self.untold);
            let ty = self.ty();
            // All that are left out in it are one error.
            let untold = std::mem::replace(&mut self.untold, around);
            if let Some(first) = untold.first() {
                let wrong = if untold.len() == 1 { OfLifetime::LeftOut } else { OfLifetime::SeveralLeftOut };
                self.sol.error(wrong, *first)
            }
            ty
        } else {
            Ok(self.sol.ty.plain.unit)
        }
    }

    /// The lifetimes with a name that the innermost binder binds and that these types name, but none of `inputs`: there
    /// what stands within an associated type does not tell what a lifetime is.
    fn only_in(&self, outputs: &[Ty], inputs: &[Ty]) -> Vec<Symbol> {
        let Some(binder) = self.binders.last().filter(|_| self.sol.door.binds_lifetimes()) else { return vec![] };
        let names = (0..).zip(&binder.names).filter(|(_, name)| **name != NAMELESS);
        let only = |n: &u16| {
            outputs.iter().any(|ty| self.binds_in(*ty, 0, *n, true))
                && !inputs.iter().any(|ty| self.binds_in(*ty, 0, *n, false))
        };
        names.filter(|(n, _)| only(n)).map(|(_, name)| *name).collect()
    }
    /// Does the type name lifetime `n` of the binder that is `depth` further out? `all`: also within associated types.
    fn binds_in(&self, ty: Ty, depth: u16, n: u16, all: bool) -> bool {
        let terms = &self.sol.ty.a.terms;
        match terms.kind(ty) {
            TermKind::Bound(outwards, which) => (outwards, which) == (depth, n),
            TermKind::Assoc(_) if !all => false,
            kind => {
                let inside = depth + u16::from(kind.binds());
                terms.children(ty).iter().any(|part| self.binds_in(*part, inside, n, all))
            }
        }
    }
    /// The parameter of a `for<..>` or an item at this token has a name that it can't have. `others`: those of the same
    /// list before it.
    fn name_of_lifetime(&mut self, at: usize, others: &[Symbol]) {
        let name = self.tape.toks.sym(at);
        let is_around = |binder: &Binder| binder.names.contains(&name);
        let wrong = match self.sol.door.text(name) {
            "'_" => OfLifetime::Placeholder,
            "'static" => OfLifetime::NoName(name),
            _ if others.contains(&name) || self.binders.iter().any(is_around) => OfLifetime::Shadows(name),
            _ if self.declared_lifetime(name).is_some_and(|is| is != self.sol.ty.plain.erased) => OfLifetime::Shadows(name),
            _ => return,
        };
        self.wrong_lifetime(wrong, at)
    }
    fn for_lifetimes(&mut self) -> Res<Vec<Symbol>> {
        let mut names = Vec::new();
        if self.eat(Kind::For) {
            self.expect(Kind::Lt)?;
            while self.peek() == Kind::Lifetime {
                self.name_of_lifetime(self.at, &names);
                names.push(self.tape.toks.sym(self.at));
                self.at += 1;
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.close_angle()?;
        }
        counts_as_binder(&names)?;
        Ok(names)
    }

    fn ask(&mut self, space: Space, name: Tok) -> Option<Def> {
        if let Some(me) = self.of_header.filter(|_| name.kind == Kind::SelfType && space == Space::Types) {
            let within = outwards(self.binders.len().saturating_sub(1));
            let me = self.sol.ty.a.terms.inwards(me, within);
            return Some(Def::Type(Scheme { erased: me, written: me }));
        }
        let of_macro = self.tape.scope_of(name.mark);
        of_macro
            .and_then(|scope| self.sol.door.name(scope, space, name.sym))
            .or_else(|| self.sol.door.name(self.scope, space, name.sym))
    }

    /// `Self`, or a plain type.
    fn declared_self(&mut self, ty: Scheme) -> Ty {
        if self.is_written.is_some() {
            ty.written
        } else {
            self.sol.normal(ty.erased)
        }
    }
    /// The length of an array, or a constant as an argument. `of`: its type, if the door has told it.
    pub fn constant(&mut self, of: Option<Ty>, is: Unnamed) -> Res<Ty> {
        let from = self.at;
        match (self.simple_constant(of, is), self.peek()) {
            (Ok(value), Kind::Comma | Kind::CloseBracket | Kind::CloseBrace | Kind::CloseNone) => {
                return Ok(value);
            }
            (Ok(value), Kind::Gt | Kind::Shr | Kind::Ge | Kind::ShrEq) if is == Unnamed::Argument => return Ok(value),
            // `[T; 16 / N]`
            (Ok(_) | Err(Problem::Missing(Missing::ConstantOfType)), _) => {}
            (wrong, _) => return wrong,
        }
        self.at = from;
        if is == Unnamed::Argument {
            self.stands_in_braces()?
        }
        let end = self.end_of_constant(is);
        self.worked_out(of, is, end)
    }
    /// An argument that is more than a literal or a name.
    fn stands_in_braces(&self) -> Res<()> {
        let begins = self.peek();
        let is_statement =
            matches!(begins, Kind::If | Kind::Match | Kind::Loop | Kind::While | Kind::For | Kind::Unsafe);
        if is_statement || matches!(begins, Kind::Or | Kind::OrOr | Kind::Move) {
            return Err(Wrong::NoConstArgument.into());
        }
        if matches!(begins, Kind::OpenParen | Kind::OpenBracket | Kind::And | Kind::Not | Kind::Star) {
            return Err(Wrong::ConstArgumentWithoutBraces.into());
        }
        Ok(())
    }
    /// The same for one that ends before `end`, as it stands among the arguments of a call.
    pub fn constant_up_to(&mut self, of: Option<Ty>, end: usize) -> Res<Ty> {
        let from = self.at;
        match self.simple_constant(of, Unnamed::Argument) {
            Ok(value) if self.at == end => return Ok(value),
            Ok(_) | Err(Problem::Missing(Missing::ConstantOfType)) => self.at = from,
            wrong => return wrong,
        }
        self.worked_out(of, Unnamed::Argument, end)
    }
    /// The expression up to `end` is a body of its own.
    fn worked_out(&mut self, of: Option<Ty>, is: Unnamed, end: usize) -> Res<Ty> {
        let from = self.at;
        let ty = of.ok_or(Missing::ConstantOfType)?;
        let Tape { toks, expansions, scopes, .. } = self.tape;
        let within = scopes.iter().filter(|(at, _)| (from..end).contains(&(*at as usize)));
        let mut of_it = Toks::default();
        of_it.extend_from(toks, from..end);
        let mut text = Text {
            toks: of_it,
            params: Toks::default(),
            expansions: expansions.clone(),
            scopes: within.map(|(at, scope)| (at - from as u32, *scope)).collect(),
        };
        if let Some(at) = self.lifetime_from_outside(from, end) {
            self.at = at;
            return Err(Wrong::GenericInConst.into());
        }
        if is != Unnamed::Repeat
            && let Some(at) = (from..end).find(|at| self.tape.kind(*at as u32) == Kind::SelfType)
            && let Some(Def::Type(me)) = self.ask(Space::Types, self.tape.toks.tok(at))
            && self.sol.ty.a.terms.has(me.written, Flags::PARAM.or(Flags::NAMED))
            && !self.may_compute()
        {
            self.at = at;
            return Err(Wrong::SelfInConst.into());
        }
        self.at = end;
        self.sol.door.value_in(self.scope, is, !self.in_declaration, &mut text, ty).map_err(|missing| match missing {
            Missing::WrongConstant => Wrong::InConstant.into(),
            missing => missing.into(),
        })
    }
    /// Whether constants without a name may compute with parameters.
    fn may_compute(&self) -> bool {
        let door = &self.sol.door;
        ["generic_const_exprs", "min_generic_const_args"]
            .iter()
            .any(|name| door.has_named_feature(self.scope, name))
    }
    /// Where a constant names a lifetime of the item around it: one that is no label and that it doesn't declare.
    fn lifetime_from_outside(&self, from: usize, end: usize) -> Option<usize> {
        let kind = |at: usize| self.tape.kind(at as u32);
        let mut declared: Vec<Symbol> = vec![];
        for at in from..end {
            if kind(at) != Kind::Lifetime {
                continue;
            }
            let name = self.tape.toks.sym(at);
            let is_label = at > from && matches!(kind(at - 1), Kind::Break | Kind::Continue)
                || kind(at + 1) == Kind::Colon
                    && matches!(kind(at + 2), Kind::Loop | Kind::While | Kind::For | Kind::OpenBrace);
            // `for<'a, 'b>`, `fn f<'a: 'b>` and `impl<'a>`
            let is_of_list = |at: usize| matches!(kind(at), Kind::Lifetime | Kind::Comma | Kind::Colon | Kind::Plus);
            let open = (from..at)
                .rev()
                .find(|at| !is_of_list(*at))
                .filter(|open| kind(*open) == Kind::Lt && *open > from);
            let declares = open.is_some_and(|open| match kind(open - 1) {
                Kind::For | Kind::Impl => true,
                Kind::Ident => {
                    let what = (open > from + 1).then(|| kind(open - 2));
                    matches!(what, Some(Kind::Fn | Kind::Struct | Kind::Enum | Kind::Trait | Kind::Type))
                }
                _ => false,
            });
            if declares {
                declared.push(name)
            } else if !is_label
                && !declared.contains(&name)
                && !matches!(self.sol.door.text(name), "'static" | "'_")
                && !self.may_compute()
            {
                return Some(at);
            }
        }
        None
    }
    /// Behind the constant that is next. As an argument it is in braces, a literal or a name.
    fn end_of_constant(&self, is: Unnamed) -> usize {
        let mut at = self.at;
        loop {
            at = match self.tape.kind(at as u32) {
                Kind::End | Kind::CloseBracket | Kind::CloseBrace | Kind::CloseParen => return at,
                kind if kind.is_open() => self.tape.close(at as u32) as usize + 1,
                _ => at + 1,
            };
            let goes_on = self.tape.kind(at as u32) == Kind::PathSep
                || matches!(self.tape.kind(at as u32 - 1), Kind::PathSep | Kind::Minus);
            if is == Unnamed::Argument && !goes_on {
                return at;
            }
        }
    }
    /// Is there but one token in the brackets that open here, or other brackets of which that holds?
    fn holds_one_thing(&self) -> bool {
        let (mut open, mut close) = (self.at as u32, self.tape.close(self.at as u32));
        while matches!(self.tape.kind(open + 1), Kind::OpenBrace | Kind::OpenNone) {
            if self.tape.close(open + 1) + 1 != close {
                return false;
            }
            (open, close) = (open + 1, close - 1);
        }
        open + 2 == close
    }
    fn simple_constant(&mut self, of: Option<Ty>, is: Unnamed) -> Res<Ty> {
        let tok = self.tape.toks.tok(self.at);

        let g = self.sol.door.global();
        match self.peek() {
            Kind::Int => {
                self.at += 1;
                let Literal::Int(n, written) = *self.sol.door.literal_there(tok.sym) else {
                    return Err(Wrong::Syntax.into());
                };
                // One of another type or beyond its own: whoever reads it as an expression tells that.
                let is_other = |ty: Ty| match self.kind(ty) {
                    TyKind::Int(int) => {
                        let largest = u128::MAX >> (128 - int.bits() + int.signed() as u32);
                        written.is_some_and(|written| written != int) || n > largest
                    }
                    _ => true,
                };
                match of.filter(|ty| !is_other(*ty)).map(|ty| (self.kind(ty), ty)) {
                    Some((TyKind::Int(IntTy::Usize), _)) => Ok(self.sol.ty.length(n as u64)),
                    Some((TyKind::Int(int), ty)) => Ok(g.value(n & u128::MAX >> (128 - int.bits()), ty)),
                    _ => Err(Missing::ConstantOfType.into()),
                }
            }
            Kind::True | Kind::False if of.is_none_or(|ty| ty == self.sol.ty.plain.bool) => {
                self.at += 1;
                Ok(g.value((tok.kind == Kind::True).into(), self.sol.ty.plain.bool))
            }
            Kind::Underscore if self.in_declaration => Err(Wrong::PlaceholderInItem.into()),
            Kind::Underscore => {
                self.at += 1;
                Ok(self.hole(ParamKind::Const))
            }
            Kind::Ident if !matches!(self.peek_at(1), Kind::PathSep) => match self.ask(Space::Values, tok) {
                Some(Def::ConstParam(n)) => {
                    self.at += 1;
                    Ok(self.sol.ty.mk(TermKind::Param(n), &[]))
                }
                Some(Def::Const(id)) => match self.sol.door.constant_term(id) {
                    Some(value) if of.is_none_or(|ty| self.sol.ty.a.terms.children(value).first() == Some(&ty)) => {
                        self.at += 1;
                        Ok(value)
                    }
                    _ => Err(Missing::ConstantOfType.into()),
                },
                _ => Err(Missing::ConstantOfType.into()),
            },
            // All of it, and not only the beginning, as in `[u8; m!().len()]`.
            Kind::OpenNone
                if self.holds_one_thing()
                    && self.end_of_constant(is) == self.tape.close(self.at as u32) as usize + 1 =>
            {
                self.at += 1;
                let ty = self.constant(of, Unnamed::Argument)?;
                self.expect(Kind::CloseNone)?;
                Ok(ty)
            }
            Kind::OpenBrace
                if self.holds_one_thing()
                    && self.end_of_constant(is) == self.tape.close(self.at as u32) as usize + 1 =>
            {
                self.at += 1;
                let has_more_braces = self.peek() == Kind::OpenBrace;
                let ty = self.constant(of, Unnamed::Argument)?;
                // `{ N }` is but the parameter, `{ { N } }` computes something.
                if has_more_braces && matches!(self.sol.ty.a.terms.kind(ty), TermKind::Param(_)) && !self.may_compute()
                {
                    return Err(Wrong::GenericInConst.into());
                }
                self.expect(Kind::CloseBrace)?;
                Ok(ty)
            }
            _ => Err(Missing::ConstantOfType.into()),
        }
    }

    /// The name behind the `::` that is next, if there is one.
    fn name_behind(&self) -> Option<Symbol> {
        let is_there = self.peek() == Kind::PathSep && self.peek_at(1) == Kind::Ident;
        is_there.then(|| self.tape.toks.sym(self.at + 1))
    }
    /// What the first name of a path is, `::` before it included. It is read.
    fn first_of_path(&mut self) -> Option<Def> {
        let is_of_crate = self.eat(Kind::PathSep);
        let name = self.tape.toks.tok(self.at);
        self.at += 1;
        if is_of_crate {
            self.sol.door.name_of_crate(self.scope, name.at, Space::Types, name.sym)
        } else {
            self.ask(Space::Types, name)
        }
    }
    /// What was named last takes no arguments.
    fn no_args(&self) -> Res<()> {
        let at = usize::from(self.peek() == Kind::PathSep);
        match self.peek_at(at) {
            Kind::Lt | Kind::Shl => Err(Wrong::ArgsNotAllowed.into()),
            _ => Ok(()),
        }
    }
    fn path(&mut self) -> Res<Ty> {
        let start = self.at;
        let mut def = self.first_of_path();
        let first = self.tape.toks.tok(self.at - 1);
        if let Some(Def::Module(module)) = def
            && let Some(plain) = self.sol.plain_type(module, first.sym, self.name_behind())
        {
            def = Some(Def::Type(plain));
        }
        let mut within = None;
        while let Some(Def::Module(module)) = def {
            within = Some(module);
            self.no_args()?;
            self.expect(Kind::PathSep)?;
            let name = self.tape.toks.tok(self.at);
            self.at += 1;
            def = self
                .sol
                .door
                .within(self.tape.scope_of(name.mark), module, Space::Types, name.sym);
        }
        let last = self.at - 1;
        match def {
            Some(Def::Param(n)) => {
                self.no_args()?;
                let ty = self.sol.ty.mk(TermKind::Param(n), &[]);
                self.assoc_after(ty)
            }
            Some(Def::Type(ty)) => {
                // `i32<>`
                if self.peek() == Kind::Lt && self.peek_at(1) == Kind::Gt {
                    self.at += 2
                }
                self.no_args()?;
                let ty = self.declared_self(ty);
                // `Self::Name` in an impl of a trait is first of all what that trait has: `impl A<B<T>> for T where T:
                // A<T>`.
                if first.kind == Kind::SelfType
                    && self.peek() == Kind::PathSep
                    && self.peek_at(1) == Kind::Ident
                    && let Some((of, goal)) = self.sol.own_trait
                    && self.sol.ty.a.terms.child(goal, 0) == ty
                    && let Some(assoc) = self.sol.door.own_assoc_named(of, self.tape.toks.sym(self.at + 1))
                {
                    self.at += 2;
                    let args = self.sol.ty.kids(goal);
                    let is = self.assoc_with(assoc, args)?;
                    return self.assoc_after(is);
                }
                self.assoc_after(ty)
            }
            Some(Def::Adt(adt)) => {
                let generics = self.sol.door.generics_of(Defaults::Adt(adt));
                let args = self.args_of(Some(Defaults::Adt(adt)), generics, 0, Takes::OfType)?;
                let args = self.fill_up(Defaults::Adt(adt), generics, args, 0);
                let args = self.of_name(last, args)?;
                let ty = self.sol.ty.mk(TermKind::Adt(adt), &args);
                self.assoc_after(ty)
            }
            Some(Def::Alias(d)) => {
                let alias = self.sol.door.alias(d);
                let args = self.args_of(Some(Defaults::Alias(d)), &alias.generics, 0, Takes::OfType)?;
                let args = self.fill_up(Defaults::Alias(d), &alias.generics, args, 0);
                let args = self.of_name(last, args)?;
                let ty = self.declared(alias.ty, &args);
                self.assoc_after(ty)
            }
            Some(Def::Trait(_)) if self.is_bare_object(first, start) => {
                self.at = start;
                self.dyn_ty()
            }
            Some(Def::Trait(_)) if self.peek() == Kind::PathSep => {
                self.at = start;
                Err(Wrong::AmbiguousAssocType.into())
            }
            Some(Def::Trait(of)) => {
                let generics = self.sol.door.generics_of(Defaults::Trait(of));
                if generics.kinds.contains(&ParamKind::Lifetime) && !matches!(self.peek(), Kind::Lt | Kind::Shl) {
                    self.owner = last;
                    self.lifetime_left_out(true);
                }
                self.at = last;
                Err(Wrong::TraitAsType.into())
            }
            Some(_) => {
                self.at = last;
                Err(Wrong::NotAType.into())
            }
            None => {
                let goes_on = self.peek() == Kind::PathSep;
                self.at = last;
                let is_argument = std::mem::take(&mut self.is_name_as_argument);
                Err(match self.why_unnamed(within) {
                    Wrong::NoSuchName if goes_on => Wrong::NoSuchPath,
                    // It may have been meant as a constant.
                    Wrong::OnlyValue if is_argument => Wrong::ConstantForType,
                    wrong => wrong,
                }
                .into())
            }
        }
    }
    /// Why the name here means nothing, in this module or else in the scope.
    fn why_unnamed(&self, within: Option<ModuleId>) -> Wrong {
        let name = self.tape.toks.tok(self.at);
        let from = if within.is_some() {
            self.tape.scope_of(name.mark)
        } else {
            Some(self.scope)
        };
        self.sol.door.why_unnamed(from, within, name, Space::Types)
    }

    /// May the name of a trait, `first` at `start`, be a type? For `&$x` with an `$x:path` rustc asks for the edition
    /// of the macro, whose `&` stands before it here; `assert_obj_safe!` lives by that.
    fn is_bare_object(&self, first: Tok, start: usize) -> bool {
        let before = start.checked_sub(1).map(|before| self.tape.toks.tok(before));
        [Some(first), before]
            .into_iter()
            .flatten()
            .any(|tok| self.sol.door.edition_at(tok.at) < 2021)
    }

    /// `T::Name`: the trait is that of a bound of `T`, or of the impl that this is in.
    fn assoc_after(&mut self, ty: Ty) -> Res<Ty> {
        if self.peek() != Kind::PathSep || self.peek_at(1) != Kind::Ident {
            return Ok(ty);
        }
        // `T::name(..)` and `T::NAME` are no types: the path goes on for whoever asked.
        let name = self.tape.toks.sym(self.at + 1);
        let Some((assoc, args)) = self.assoc_named(ty, name) else {
            // In a declaration nobody does. The bound that tells it may stand further behind.
            if self.in_declaration {
                self.at += 1;
                return Err(match self.kind(ty) {
                    TyKind::Param(_) => Wrong::NoSuchAssocType,
                    TyKind::Adt(adt, _) if self.sol.adt(adt).is_enum => Wrong::NoSuchVariant,
                    _ => Wrong::AmbiguousAssocType,
                }
                .into());
            }
            return Ok(ty);
        };
        self.at += 2;
        let is = self.assoc_with(assoc, args)?;
        self.assoc_after(is)
    }
    /// `ty::name`, an associated type; the cursor is behind the name.
    pub fn assoc_of(&mut self, ty: Ty, name: Symbol) -> Res<Option<Ty>> {
        let found = self.assoc_named(ty, name);
        found.map(|(assoc, args)| self.assoc_with(assoc, args)).transpose()
    }
    /// The associated type of this name, and the arguments of its trait.
    fn assoc_named(&mut self, ty: Ty, name: Symbol) -> Option<(AssocId, Tys)> {
        if self.in_declaration {
            return self.assoc_assumed(ty, name);
        }
        if self.is_written.is_some() {
            let erased = self.without_lifetimes(ty);
            let (assoc, args) = self.assoc_named_of(erased, name)?;
            // The trait is found without lifetimes, but `Self::Name` in `impl A for B<'a>` is that of `B<'a>`.
            let mut args = self.sol.ty.list(args).to_vec();
            if let Some(whose) = args.first_mut().filter(|whose| **whose == erased) {
                *whose = ty
            }
            return Some((assoc, self.sol.ty.make_list(&args)));
        }
        self.assoc_named_of(ty, name)
    }
    fn assoc_named_of(&mut self, ty: Ty, name: Symbol) -> Option<(AssocId, Tys)> {
        if let Some(found) = self.assoc_of_impl(ty, name).filter(|_| self.is_self_of_impl(ty, name)) {
            return Some(found);
        }
        let may_be_several = matches!(self.kind(ty), TyKind::Param(_));
        let mut found = None;
        for (of, goal) in self.sol.bounds_on(ty) {
            let Some((_, assoc)) = self.sol.door.trait_(of).assocs.iter().find(|a| a.0 == name).copied() else {
                continue;
            };
            match found {
                None => found = Some((assoc, self.sol.ty.kids(goal))),
                Some((first, _)) if first != assoc && may_be_several => {
                    let at = self.tape.toks.at(self.at - 1);
                    self.sol.error(Wrong::AssocOfSeveral, at);
                    break;
                }
                _ => {}
            }
        }
        found.or_else(|| self.assoc_of_impl(ty, name))
    }
    /// Is this `Self::Name` in an impl of a trait? Then the trait of the impl says what it is, whatever bounds say of the
    /// same type, which may have several of that name. rustc: `lower_type_relative_path`.
    pub(super) fn is_self_of_impl(&self, ty: Ty, name: Symbol) -> bool {
        let is_self = |back: usize| {
            self.at.checked_sub(back).is_some_and(|at| {
                let at = at as u32;
                self.tape.kind(at) == Kind::SelfType
                    && self.tape.kind(at + 1) == Kind::PathSep
                    && self.tape.toks.sym(at as usize + 2) == name
            })
        };
        // The cursor is at the `::` or behind the name.
        !matches!(self.kind(ty), TyKind::Param(_)) || is_self(1) || is_self(3)
    }
    /// The associated type of this name that the impl around has, or a trait above that of the impl, if `ty` is what it
    /// is for.
    pub(super) fn assoc_of_impl(&mut self, ty: Ty, name: Symbol) -> Option<(AssocId, Tys)> {
        let trait_ref = self.sol.own_trait?;
        if self.sol.ty.a.terms.child(trait_ref.1, 0) != ty {
            return None;
        }
        let (assoc, pattern) = self.sol.door.assoc_named(trait_ref.0, name)?;
        let args = self.sol.ty.kids(trait_ref.1);
        let goal = self.sol.plain_inst(pattern, args);
        Some((assoc, self.sol.ty.kids(goal)))
    }

    fn assoc(&mut self, of: TraitId, args: &[Ty], name: Symbol) -> Res<Ty> {
        let (assoc, pattern) = self.sol.door.assoc_named(of, name).ok_or(Wrong::NoSuchAssocType)?;
        let args = self.args_of_owner(of, assoc, pattern, args);
        let args = self.sol.ty.make_list(&args);
        self.assoc_with(assoc, args)
    }
    /// The type itself. `args`: those of the trait. Its own parameters follow: lifetimes, and what is written.
    pub fn assoc_with(&mut self, assoc: AssocId, args: Tys) -> Res<Ty> {
        let mut all = self.sol.ty.list(args).to_vec();
        let own = self.sol.door.assoc_generics(assoc, all.len());
        // `T::Item::new()` leaves out what is found by its use.
        let takes = if self.in_expr { Takes::OfFn } else { Takes::OfItem };
        let written = self.generic_args(&own, all.len(), takes)?;
        all.extend(written);
        while all.len() < own.kinds.len() {
            let left_out = match own.kinds[all.len()] {
                ParamKind::Lifetime if self.is_written.is_some() => {
                    self.owner = self.at - 1;
                    self.lifetime_left_out(true)
                }
                kind => self.hole(kind),
            };
            all.push(left_out);
        }
        let args = self.sol.ty.make_list(&all);
        // What the item demands of its own parameters: that shows no more when it is known which type this is.
        if !self.in_declaration && self.is_written.is_none() && !own.kinds.is_empty() {
            self.sol.need_of_item(assoc, args, self.tape.toks.at(self.at.saturating_sub(1)))
        }
        Ok(self.associated(assoc, args))
    }

    /// `<A, B>` or `::<A, B>`, if it is there, for the parameters from `from` on: with a place for each lifetime.
    pub fn generic_args(&mut self, generics: &Generics, from: usize, takes: Takes) -> Res<Vec<Ty>> {
        self.args_of(None, generics, from, takes)
    }
    /// `of`: the item, if objects among its arguments may have a lifetime by its bounds.
    fn args_of(&mut self, of: Option<Defaults>, generics: &Generics, from: usize, takes: Takes) -> Res<Vec<Ty>> {
        // `size_of::<A>()`: within the brackets stand types, for which defaults count.
        let in_expr = std::mem::take(&mut self.in_expr);
        let name = self.at - 1;
        self.owner = name;
        let args = self.args_in_brackets(of, generics, from, takes);
        self.owner = name;
        self.in_expr = in_expr;
        self.of_name(name, args)
    }
    /// That the number of arguments is wrong is said of the name before them.
    fn of_name<T>(&mut self, name: usize, args: Res<T>) -> Res<T> {
        let of_count = |wrong: &Wrong| {
            let of_lifetimes = matches!(wrong, Wrong::LifetimeArgCount | Wrong::OfLifetime(OfLifetime::Count { .. }));
            of_lifetimes || *wrong == Wrong::GenericArgCount
        };
        if matches!(&args, Err(Problem::Wrong(wrong)) if of_count(wrong)) {
            self.at = name
        }
        args
    }
    fn are_as_many(&mut self, of: Option<Defaults>, takes: Takes, given: Counts, wanted: Counts) -> Res<()> {
        let (some, all) = (given.lifetimes as u32, wanted.lifetimes as u32);
        let of_lifetimes = of.map_or(Wrong::LifetimeArgCount, |of| {
            Wrong::OfLifetime(OfLifetime::Count { of, takes: all, given: some })
        });
        match takes.allows(given, wanted) {
            (true, true) => Ok(()),
            (true, false) => Err(Wrong::GenericArgCount.into()),
            (false, true) => Err(of_lifetimes.into()),
            // Each is told.
            (false, false) => {
                self.of_both = Some(of_lifetimes);
                Err(Wrong::GenericArgCount.into())
            }
        }
    }
    fn args_in_brackets(
        &mut self,
        of: Option<Defaults>,
        generics: &Generics,
        from: usize,
        takes: Takes,
    ) -> Res<Vec<Ty>> {
        let kinds = &generics.kinds[from.min(generics.kinds.len())..generics.kinds.len() - generics.unnamed];
        let mut args = Vec::new();
        if self.peek() == Kind::PathSep && matches!(self.peek_at(1), Kind::Lt | Kind::Shl) {
            self.at += 1
        }
        let mut given = Counts::default();
        let wanted = Counts::of(kinds);
        if !self.open_angle() {
            self.are_as_many(of, takes, given, wanted)?;
            return Ok(args);
        }
        while !self.at_close_angle() {
            if self.peek() == Kind::Lifetime {
                given.lifetimes += 1;
                let life = self.lifetime();
                // One that belongs to a call counts for nothing here.
                if kinds.get(args.len()) == Some(&ParamKind::Lifetime) {
                    args.push(life)
                }
            } else if self.peek() == Kind::Ident && matches!(self.peek_at(1), Kind::Eq | Kind::Colon) {
                return Err(Wrong::ConstraintNotAllowed.into());
            } else {
                given.others += 1;
                while kinds.get(args.len()) == Some(&ParamKind::Lifetime) {
                    args.push(self.lifetime_left_out(true))
                }
                let arg = if kinds.get(args.len()) == Some(&ParamKind::Const) {
                    self.constant(generics.const_type(from + args.len()), Unnamed::Argument)?
                } else {
                    let is_end = matches!(self.peek_at(1), Kind::Comma | Kind::Gt | Kind::Shr);
                    self.is_name_as_argument = self.peek() == Kind::Ident && is_end;
                    let arg = match of {
                        Some(of) => self.arg_ty(of, args.len(), &args)?,
                        None => self.ty_near(None)?,
                    };
                    self.is_name_as_argument = false;
                    arg
                };
                args.push(arg);
            }
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.close_angle()?;
        self.are_as_many(of, takes, given, wanted)?;
        Ok(args)
    }

    /// Does a default name `Self`?
    fn is_by_self(&self, of: Scheme) -> bool {
        let ts = &self.sol.ty.a.terms;
        let mut names = false;
        ts.visit(of.erased, &mut |part| {
            names |= ts.kind(part) == TermKind::Param(0);
            !names
        });
        names
    }
    /// Adds defaults, or holes, for arguments that were left out. `args` begin with parameter `from`.
    pub fn fill_up(&mut self, of: Defaults, generics: &Generics, mut args: Vec<Ty>, from: usize) -> Res<Vec<Ty>> {
        let kinds = &generics.kinds[from..generics.kinds.len() - generics.unnamed];
        if args.len() > kinds.len() {
            return Err(Wrong::GenericArgCount.into());
        }
        let written = !args.is_empty();
        // In an expression all may be left out, but not some of them.
        let is_told = kinds[..args.len()].iter().any(|kind| *kind != ParamKind::Lifetime);
        while args.len() < kinds.len() {
            let default = self.sol.door.default_of(of, (from + args.len()) as u32);
            let ty = match default {
                // `dyn Add`, whose `Rhs` is `Self`
                Some(ty) if matches!(of, Defaults::Trait(_)) && args[0] == self.sol.ty.plain.erased && self.is_by_self(ty) => {
                    return Err(Wrong::DefaultNamesSelf.into());
                }
                Some(ty) if written || !self.in_expr => self.declared(ty, &args),
                None if kinds[args.len()] != ParamKind::Lifetime && (is_told || !self.in_expr) => {
                    return Err(Wrong::GenericArgCount.into());
                }
                _ => match kinds[args.len()] {
                    ParamKind::Lifetime => self.lifetime_left_out(true),
                    kind => self.hole(kind),
                },
            };
            args.push(ty);
        }
        Ok(args)
    }

    /// The trait at the end of the path here, without its arguments.
    fn trait_named(&mut self) -> Res<TraitId> {
        let mut def = self.first_of_path();
        let mut within = None;
        while let Some(Def::Module(module)) = def {
            within = Some(module);
            self.expect(Kind::PathSep)?;
            let name = self.tape.toks.tok(self.at);
            self.at += 1;
            def = self
                .sol
                .door
                .within(self.tape.scope_of(name.mark), module, Space::Types, name.sym);
        }
        let Some(Def::Trait(of)) = def else {
            self.at -= 1;
            return Err(match self.why_unnamed(within) {
                _ if def.is_some() => Wrong::NotATrait,
                Wrong::NoSuchName => Wrong::NoSuchTrait,
                Wrong::OnlyValue => Wrong::NoTraitButValue,
                wrong => wrong,
            }
            .into());
        };
        Ok(of)
    }
    /// `Trait<A, Name = B>` or `Fn(A) -> B`: the trait, its arguments with `Self` first, and what was said of its
    /// associated types, each with the arguments of the trait that has it.
    #[allow(clippy::type_complexity)]
    pub fn trait_ref(&mut self, self_ty: Option<Ty>) -> Res<(TraitId, Vec<Ty>, Vec<(AssocId, Vec<Ty>, Ty)>)> {
        let of = self.trait_named()?;
        let last = self.at - 1;
        let placeholder = self_ty.unwrap_or(self.sol.ty.plain.erased);
        let generics = self.sol.door.generics_of(Defaults::Trait(of));
        let mut args = vec![placeholder];
        let mut assocs = Vec::new();
        // `Into::<u16>`, as `$x:path` of a macro has it, too
        if self.peek() == Kind::PathSep && matches!(self.peek_at(1), Kind::Lt | Kind::Shl | Kind::OpenParen) {
            self.at += 1
        }
        if self.eat(Kind::OpenParen) {
            let mut params = Vec::new();
            // Of `F: Fn(&u8)` nobody has begun a binder: there all is erased.
            if let Some(binder) = self.binders.last_mut() {
                binder.elides = Elides::New
            }
            while self.peek() != Kind::CloseParen {
                params.push(self.ty_near(None)?);
                if let Some(binder) = self.binders.last_mut() {
                    binder.end_of_param()
                }
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.expect(Kind::CloseParen)?;
            let lifetimes = generics.kinds[1..]
                .iter()
                .take_while(|kind| **kind == ParamKind::Lifetime)
                .count();
            self.owner = last;
            for _ in 0..lifetimes {
                args.push(self.lifetime_left_out(true))
            }
            args.push(self.sol.ty.make_tuple(&params));
            // `trait A<T, V = T>` as `A(u8)`.
            args = self.fill_up(Defaults::Trait(of), generics, args, 0)?;
            if let Some(binder) = self.binders.last_mut() {
                binder.end_of_params()
            }
            let result_at = self.at + 1;
            let ret = self.result()?;
            if let Some(name) = self.sol.door.symbol("Output") {
                self.item_names(name, result_at, ret, &args)
            }
            let output = self.sol.door.output_of_fn(of);
            assocs.push((output, args.clone(), ret));
        } else if self.open_angle() {
            let (mut named, mut bounded, mut lifetimes) = (Vec::new(), Vec::new(), 0);
            self.owner = last;
            while !self.at_close_angle() {
                let behind_name = self.behind_assoc_name();
                if self.tape.kind(behind_name as u32) == Kind::Colon && self.in_declaration {
                    let name = (self.ident()?, self.at);
                    self.at = behind_name + 1;
                    bounded.push((name, self.at));
                    loop {
                        self.skip_one();
                        if !self.eat(Kind::Plus) {
                            break;
                        }
                    }
                } else if self.tape.kind(behind_name as u32) == Kind::Eq {
                    let name = (self.ident()?, self.at);
                    self.at = behind_name + 1;
                    // What an object lives for follows neither from the trait's lifetimes nor from the item's own.
                    let has_lifetimes = generics.kinds.contains(&ParamKind::Lifetime)
                        || (name.1..behind_name).any(|at| self.tape.toks.kind(at) == Kind::Lifetime);
                    let ty = if has_lifetimes { self.ty_unclear()? } else { self.ty_near(None)? };
                    self.owner = last;
                    named.push((name, ty));
                } else if self.peek() == Kind::Lifetime {
                    let life = self.lifetime();
                    lifetimes += 1;
                    if generics.kinds.get(args.len()) == Some(&ParamKind::Lifetime) {
                        args.push(life)
                    }
                } else {
                    if !named.is_empty() || !bounded.is_empty() {
                        return Err(Wrong::ArgsBehindConstraint.into());
                    }
                    while generics.kinds.get(args.len()) == Some(&ParamKind::Lifetime) {
                        args.push(self.lifetime_left_out(true))
                    }
                    args.push(if generics.kinds.get(args.len()) == Some(&ParamKind::Const) {
                        self.constant(generics.const_type(args.len()), Unnamed::Argument)?
                    } else {
                        self.arg_ty(Defaults::Trait(of), args.len(), &args)?
                    });
                    self.owner = last;
                }
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.close_angle()?;
            let takes = Counts::of(&generics.kinds).lifetimes;
            if lifetimes != 0 && lifetimes != takes {
                self.at = last;
                let of = Defaults::Trait(of);
                return Err(OfLifetime::Count { of, takes: takes as u32, given: lifetimes as u32 }.into());
            }
            let filled = self.fill_up(Defaults::Trait(of), generics, args, 0);
            args = self.of_name(last, filled)?;
            for (name, ty) in named {
                let (assoc, args) = self.assoc_of_trait(of, &args, name)?;
                if assocs.iter().any(|told| told.0 == assoc && told.1 == args) {
                    self.at = name.1 - 1;
                    return Err(Wrong::AssocTwice.into());
                }
                self.item_names(name.0, name.1 - 1, ty, &args);
                assocs.push((assoc, args, ty));
            }
            for (name, at) in bounded {
                let (assoc, args) = self.assoc_of_trait(of, &args, name)?;
                self.of_assocs.push((assoc, args, at));
            }
        }
        self.owner = last;
        let args = self.fill_up(Defaults::Trait(of), generics, args, 0);
        let args = self.of_name(last, args)?;
        Ok((of, args, assocs))
    }
    /// `Trait<Name = ty>`: whether the lifetimes of the `for<..>` around it that `ty` names are in the arguments, too.
    fn item_names(&mut self, item: Symbol, at: usize, ty: Ty, args: &[Ty]) {
        for name in self.only_in(&[ty], args) {
            self.wrong_lifetime(OfLifetime::OnlyInItem(item, name), at)
        }
    }

    /// The arguments of the trait that declares `assoc`, which is `of` or one above it, for those of `of`. `pattern`:
    /// see `Noted::assoc_named`.
    fn args_of_owner(&mut self, of: TraitId, assoc: AssocId, pattern: Ty, args: &[Ty]) -> Vec<Ty> {
        // What traits above get has its lifetimes erased.
        if self.sol.door.trait_of(assoc) == Some(of) {
            return args.to_vec();
        }
        let list = self.sol.ty.make_list(args);
        let goal = self.sol.plain_inst(pattern, list);
        self.sol.ty.a.terms.children(goal).to_vec()
    }
    /// Behind `Name` or `Name<..>` in a list of arguments, if a name is next.
    fn behind_assoc_name(&self) -> usize {
        match (self.peek(), self.peek_at(1)) {
            (Kind::Ident, Kind::Lt) => {
                let end = self.tape.angle_end(self.at as u32 + 1) as usize;
                // The end of the list around it may be the second half of the last token: `Into<Option<u8>>=V`.
                let depth: i32 = (self.at + 1..end)
                    .map(|at| match self.tape.kind(at as u32) {
                        Kind::Lt => 1,
                        Kind::Shl => 2,
                        Kind::Gt => -1,
                        Kind::Shr => -2,
                        _ => 0,
                    })
                    .sum();
                if depth == 0 {
                    end
                } else {
                    self.at
                }
            }
            (Kind::Ident, _) => self.at + 1,
            _ => self.at,
        }
    }
    /// The associated type that a list of arguments for the trait `of` names, and its arguments: those of the trait
    /// that has it, then its own, which stand at the place behind the name.
    fn assoc_of_trait(&mut self, of: TraitId, args: &[Ty], (name, at): (Symbol, usize)) -> Res<(AssocId, Vec<Ty>)> {
        let (assoc, pattern) = self.sol.door.assoc_named(of, name).ok_or(Wrong::NoSuchAssocType)?;
        let mut all = self.args_of_owner(of, assoc, pattern, args);
        if self.tape.kind(at as u32) == Kind::Lt {
            let here = (std::mem::replace(&mut self.at, at), std::mem::take(&mut self.half));
            let own = self.sol.door.assoc_generics(assoc, all.len());
            let own = self.generic_args(&own, all.len(), Takes::OfItem);
            (self.at, self.half) = here;
            all.extend(own?);
        } else if !self.sol.door.assoc_generics(assoc, all.len()).kinds[all.len()..].is_empty() {
            // `C<DType = T>`, where that has parameters of its own.
            return Err(Wrong::GenericArgCount.into());
        }
        Ok((assoc, all))
    }

    pub fn kind(&self, ty: Ty) -> TyKind {
        self.sol.ty.kind(ty)
    }
}
