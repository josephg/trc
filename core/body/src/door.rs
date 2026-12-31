//! The only way out of a body: `Door` says what it can ask, and `Noted` writes down each question before it asks.

use crate::items::*;
use crate::problem::{Missing, Wrong};
use crate::token::{Literal, LiteralRead, Symbol, Text, Tok};
use crate::types::{AssocId, ClosureItem, Ty};
use derust_traits::env::{Env, Envs};
use derust_traits::ids::{CoroutineId, Crates, Item, OpaqueId};
use derust_traits::items::{Coroutine, FnItem, Items, Scheme};
use derust_traits::term::{Global, Kind as TermKind};
use rustc_hash::FxHashSet;

/// See `Door::object_lifetime`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectLifetime {
    Static,
    /// This lifetime of the same item.
    Param(u32),
    /// There are bounds with several lifetimes.
    Unclear,
}

/// All that a body can ask about things outside of itself, beside what the solver asks for it. Whoever implements it
/// notes nothing: `Noted` does.
///
/// - Answers do not change while `self` is lent. A row may be made when it is first asked for.
/// - `None` and an empty list say that there is no such thing, and never that it is not known.
/// - Each thing is named once: a trait that is in scope in two ways stands in `traits_with` once.
/// - Numbers are given out by the implementation. A body only compares them.
/// What a value of a type with this trait may be between threads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BetweenThreads {
    Sent,
    Shared,
}
pub trait Door: Items {
    /// Do types say which lifetimes a `for<..>` in them binds? If not, all are erased, and the reader binds none.
    fn binds_lifetimes(&self) -> bool {
        true
    }
    /// What a name means in this scope and those around it, but for variables.
    fn name(&self, from: ScopeId, space: Space, name: Symbol) -> Option<Def>;
    /// What `::name` means there, a crate or until edition 2018 an item of this one. `at`: the place of the name.
    fn name_of_crate(&self, from: ScopeId, _at: u32, space: Space, name: Symbol) -> Option<Def> {
        Door::name(self, from, space, name)
    }
    /// What `module::name` means for who stands in `from`: nothing if it can't be seen from there, or if globs give
    /// several things of that name.
    fn within(&self, from: Option<ScopeId>, module: ModuleId, space: Space, name: Symbol) -> Option<Def>;
    /// Why `name`, which stands at `at`, means nothing in `from`, or in `module`, if there is one before it.
    fn why_unnamed(&self, _: Option<ScopeId>, _: Option<ModuleId>, _at: u32, _: Space, _: Symbol) -> Wrong {
        Wrong::NoSuchName
    }
    /// Is what only `module` and those in it may see visible in this scope?
    fn reaches(&self, from: ScopeId, module: ModuleId) -> bool;
    /// The traits in scope that have an item of this name.
    fn traits_with(&self, from: ScopeId, name: Symbol) -> &[TraitId];
    /// The items of this name in impls without a trait, for types with this head.
    fn inherent(&self, head: Head, name: Symbol) -> &[Member];
    /// Whether some method of this name takes `Self` in a way of its own, as `self: Rc<Self>`.
    fn has_odd_method(&self, name: Symbol) -> bool;

    fn func(&self, id: FnId) -> &Func;
    fn adt(&self, id: AdtId) -> &Adt;
    fn trait_(&self, id: TraitId) -> &Trait;
    fn const_(&self, id: ConstId) -> &Const;
    /// Asked of a constant whose type does not tell. `Err`: this door can't say it yet.
    fn qualities(&self, id: ConstId) -> Result<Qualities, Missing>;
    /// A constant as an argument of a type, if its value is known and a number.
    fn constant_term(&self, _: ConstId) -> Option<Ty> {
        None
    }
    /// The value of a constant with these arguments. `None`: these don't say it, as they name parameters.
    fn value(&self, _: ConstId, _args: &[Ty]) -> Option<Value> {
        None
    }
    /// What a constant is worth that stands in a type of a body, as an argument of a type: the `N * 2` of `[u8; N *
    /// 2]`. It is a body of its own, which sees the items of the scope but no parameters. What is wrong with it is told
    /// by whoever implements this. `Err`: this door can't say it yet.
    fn value_in(&self, _from: ScopeId, _is: Unnamed, _in_body: bool, _text: &mut Text, _ty: Ty) -> Result<Ty, Missing> {
        Err(Missing::ConstantOfType)
    }
    /// The lifetime of an object that says none and stands for parameter `param` of this item: `T: 'a` in its bounds.
    /// Parameter 0 of a trait is `Self`: of its own objects, by its bounds and those of the traits above it.
    fn object_lifetime(&self, _of: Defaults, _param: u32) -> Option<ObjectLifetime> {
        None
    }
    /// What the `impl Trait` at `at` in the text of a declaration is: a parameter of its fn, or an opaque type.
    fn impl_trait(&self, _from: ScopeId, _at: u32) -> Option<Ty> {
        None
    }
    fn alias(&self, id: AliasId) -> &Alias;

    // What the reader of types asks. Declarations are read by it as well, so an answer must hang on no other
    // declaration than it has to: a row of the item may need the very one that is being read.

    /// The parameters of a type, a trait or an alias.
    fn generics_of(&self, of: Defaults) -> &Generics {
        match of {
            Defaults::Adt(id) => &Door::adt(self, id).generics,
            Defaults::Trait(id) => &Door::trait_(self, id).generics,
            Defaults::Alias(id) => &self.alias(id).generics,
        }
    }
    /// The parameters of an associated type: those of its trait, of which there are `outer`, then its own.
    fn generics_of_assoc(&self, id: AssocId, outer: usize) -> Generics {
        let Some(assoc) = self.assoc(id) else {
            return Generics::default();
        };
        let consts = const_params(self.terms(), &assoc.clauses);
        Generics { kinds: assoc.params.clone(), outer, unnamed: 0, consts }
    }
    /// The trait that declares it.
    fn trait_with(&self, id: AssocId) -> Option<TraitId> {
        self.assoc(id).map(|assoc| assoc.of)
    }
    /// Does the crate have a feature by which `impl Trait` may stand in more places than the results of fns?
    fn names_opaque_types(&self) -> bool {
        true
    }
    /// Is it `Send` or `Sync`?
    fn between_threads(&self, _: TraitId) -> Option<BetweenThreads> {
        None
    }
    fn is_auto_trait(&self, id: TraitId) -> bool {
        Items::trait_(self, id).is_some_and(|its_trait| its_trait.is_auto)
    }
    /// What the bounds of trait `of` say of this item of a trait above it: `trait Of: Above<Item = u8>`.
    fn told_by_bounds(&self, _of: TraitId, _item: AssocId) -> Option<Ty> {
        None
    }
    /// `FnOnce::Output`
    fn output_of_fn(&self, _of: TraitId) -> AssocId {
        Door::trait_(self, Door::lang(self).fn_once).assocs[0].1
    }
    /// The associated type `name` that a trait declares itself. Asks nothing of the traits above it.
    fn own_assoc_named(&self, of: TraitId, name: Symbol) -> Option<AssocId> {
        let assocs = &Door::trait_(self, of).assocs;
        assocs.iter().find(|assoc| assoc.0 == name).map(|assoc| assoc.1)
    }
    /// The associated type `name` of a trait or of one above it: with the goal of the trait that has it, for the
    /// parameters of `of`.
    fn assoc_named(&self, of: TraitId, name: Symbol) -> Option<(AssocId, Ty)> {
        Door::trait_(self, of).supers.iter().find_map(|(sup, goal)| {
            let assocs = &Door::trait_(self, *sup).assocs;
            assocs.iter().find(|a| a.0 == name).map(|a| (a.1, *goal))
        })
    }
    /// Appends what the declaration of an associated or opaque type says, of itself and of types within it.
    fn said_of(&self, ty: Ty, out: &mut Vec<Scheme>) {
        let (bounds, inner) = match self.terms().kind(ty) {
            TermKind::Assoc(id) => match self.assoc(id) {
                Some(assoc) => (&assoc.bounds[..], &assoc.inner_bounds[..]),
                None => return,
            },
            TermKind::Opaque(id) => match self.opaque(id) {
                Some(opaque) => (&opaque.bounds[..], &opaque.inner_bounds[..]),
                None => return,
            },
            _ => return,
        };
        out.extend(bounds.iter().chain(inner))
    }

    /// The signature of a fn with its lifetimes, for a borrow checker. `None`: it has no text, or this door can't say.
    fn said(&self, _: FnId) -> Option<Said<'_>> {
        None
    }
    /// How many arguments an opaque type has, and how many lifetimes it captures. In what `said` gives these stand
    /// behind its arguments, and its bounds have them as `Named` behind these.
    fn captured_by(&self, _: OpaqueId) -> (usize, usize) {
        (0, 0)
    }
    /// The same of the fn that has this body, whose types have the numbers that they have in it.
    fn said_of_body(&self, _: BodyId) -> Option<Said<'_>> {
        None
    }
    /// Of an impl of `Drop`: the arguments of its type that may be gone by then, `#[may_dangle]`.
    fn may_dangle(&self, _: ImplId) -> Vec<u32> {
        vec![]
    }

    fn inherent_impl(&self, id: ImplId) -> &Inherent;
    /// What parameter `param` is if it is left out.
    fn default_of(&self, item: Defaults, param: u32) -> Option<Scheme>;
    /// By this, the auto traits of a `dyn` type are sorted.
    fn auto_trait_order(&self, id: TraitId) -> u128;

    fn body(&self, id: BodyId) -> &Body;
    /// Does the body belong to the library, where our own text may call `Drop::drop` by name?
    fn may_call_drop(&self, _: BodyId) -> bool {
        false
    }
    /// The associated types that an object of this trait has to name.
    fn asked_of_object(&self, _: TraitId) -> &[AssocId] {
        &[]
    }
    /// `#[rustc_no_implicit_autorefs]`: a reference to what a raw pointer leads to is to be written in a call of it.
    fn wants_no_autoref(&self, _: FnId) -> bool {
        false
    }
    /// Is `==` derived for this type?
    fn is_structural(&self, _: AdtId) -> bool {
        true
    }
    /// Does the body lack features of the processor that this fn asks for? Then a call needs `unsafe`.
    fn lacks_features_of(&self, _: BodyId, _: FnId) -> bool {
        true
    }
    /// Which closure begins at this offset, or whatever `Tok::at` counts. `None`: it was not found before.
    fn closure_at(&self, body: BodyId, at: u32) -> Option<ClosureItem> {
        self.body(body).closures.iter().find(|c| c.0 == at).map(|c| c.1)
    }
    /// A coroutine that a body has in it, as often as the body is read. Its number is that of no closure either.
    fn new_coroutine(&self, of: Coroutine) -> CoroutineId;
    /// The spelling of a name or number.
    fn text(&self, of: Symbol) -> &str;
    /// `None`: this is no spelling of a literal.
    fn literal(&self, of: Symbol) -> Option<LiteralRead<'_>>;
    /// `None`: this spelling is nowhere in the program.
    fn symbol(&self, text: &str) -> Option<Symbol>;
    fn lang(&self) -> &Lang;
    /// Of the crate that the body belongs to.
    fn krate(&self) -> CrateId;
    /// The crates that it sees.
    fn sees(&self) -> &Crates;
    /// The same for this body, if it is one of another crate that is read once more.
    fn sees_from(&self, _: BodyId) -> &Crates {
        self.sees()
    }
    fn edition(&self) -> u32;
    /// That of the crate in which a token is written: a macro may be of another one. `at`: its `Tok::at`.
    fn edition_at(&self, at: u32) -> u32 {
        let _ = at;
        self.edition()
    }
    /// Whether the crate has `#![feature(..)]` for it, or may use it for another reason: `rustc_private` with
    /// `-Zforce-unstable-if-unmarked`, and one that belongs to a feature it has (`implied_by`).
    /// `of`: the scope whose crate it is, as the body of a fn of another one may be read with this crate.
    fn has_feature(&self, of: ScopeId, name: Symbol) -> bool;
    /// Is a body with this scope of the crate that is compiled, and not one of the library that is read again for it?
    fn is_of_this_crate(&self, _of: ScopeId) -> bool {
        true
    }
    /// Is this item one of the crate that the scope is in?
    fn is_own(&self, _of: ScopeId, item: Item) -> bool {
        self.crate_of(item) == self.krate()
    }
}

/// An item whose parameters may have defaults.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Defaults {
    Adt(AdtId),
    Trait(TraitId),
    Alias(AliasId),
}

/// One thing that a body asked. A body lists all it relied on, those answered with "nothing" included. What it asked
/// the solver is not among them: the solver has a list of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Question {
    Name(ScopeId, Space, Symbol),
    NameOfCrate(ScopeId, Space, Symbol),
    Within(Option<ScopeId>, ModuleId, Space, Symbol),
    TraitsWith(ScopeId, Symbol),
    Inherent(Head, Symbol),
    OddMethod(Symbol),
    Feature(Symbol),
    Fn(FnId),
    Adt(AdtId),
    Trait(TraitId),
    Const(ConstId),
    Qualities(ConstId),
    Alias(AliasId),
    InherentImpl(ImplId),
    /// Whether there is any impl of a trait for types with this head.
    Impls(TraitId, Head),
    /// Whether a type is `Copy`, and whether it has something to drop: both hang on what is in it.
    IsCopy(Ty),
    Drops(Ty),
}

/// Marks numbers that were seen in this round, in a byte each: they are looked up all over the row, so it should be
/// short.
#[derive(Default)]
struct Seen {
    round: u8,
    when: Vec<u8>,
}

impl Seen {
    /// True the first time.
    #[inline]
    fn first(&mut self, n: u32) -> bool {
        let n = n as usize;
        if n >= self.when.len() {
            self.when.resize(n + 1, 0)
        }
        std::mem::replace(&mut self.when[n], self.round) != self.round
    }
    fn has(&self, n: u32) -> bool {
        self.when.get(n as usize) == Some(&self.round)
    }
    /// Forgets all at once; every 255th time by wiping the row.
    fn next_round(&mut self) {
        self.round = self.round.checked_add(1).unwrap_or_else(|| {
            self.when.fill(0);
            1
        })
    }
}

/// Where a name stands: in a body, and in a module if a `macro` of that has written it.
#[derive(Clone, Copy)]
pub struct Scopes {
    pub around: ScopeId,
    pub of_macro: Option<ScopeId>,
}

/// The door as a body has it: what goes through it is noted here and nowhere else, each question once, in order.
pub struct Noted<'w, W> {
    door: &'w W,
    /// A process that will end notes nothing.
    off: bool,
    list: Vec<Question>,
    /// Where the body stands: names that are looked up from there are noted by the symbol's number.
    scope: Option<ScopeId>,
    names: Seen,
    traits_with: Seen,
    inherents: Seen,
    /// By name: the head it was looked up for first in this round, which is mostly the only one.
    heads: Vec<Option<Head>>,
    fns: Seen,
    adts: Seen,
    traits: Seen,
    consts: Seen,
    aliases: Seen,
    inherent_impls: Seen,
    odd_methods: Seen,
    others: FxHashSet<Question>,
}

impl<'w, W: Door> Noted<'w, W> {
    pub fn new(door: &'w W) -> Self {
        Noted {
            door,
            off: false,
            list: Vec::new(),
            scope: None,
            names: Seen::default(),
            traits_with: Seen::default(),
            inherents: Seen::default(),
            heads: Vec::new(),
            fns: Seen::default(),
            adts: Seen::default(),
            traits: Seen::default(),
            consts: Seen::default(),
            aliases: Seen::default(),
            inherent_impls: Seen::default(),
            odd_methods: Seen::default(),
            others: FxHashSet::default(),
        }
    }
    /// Is an item visible in the scope of the body? `within`: as its row has it. That a module lies in another one is
    /// not noted: whoever moves a module gives it another number.
    pub fn is_visible(&self, within: Option<ModuleId>) -> bool {
        self.is_visible_from(None, within)
    }
    /// The same for a name that a `macro` wrote, which stands in the scope `from`, too: see `Tape::scope_of`.
    pub fn is_visible_from(&self, from: Option<ScopeId>, within: Option<ModuleId>) -> bool {
        let Some(module) = within else { return true };
        let reaches = |scope| self.door.reaches(scope, module);
        self.scope.is_none_or(reaches) || from.is_some_and(reaches)
    }
    /// Ready for a body in this scope.
    pub fn begin(&mut self, from: ScopeId) {
        self.scope = Some(from);
        self.list.clear();
        self.others.clear();
        let Noted {
            names,
            traits_with,
            inherents,
            fns,
            adts,
            traits,
            consts,
            aliases,
            inherent_impls,
            odd_methods,
            ..
        } = self;
        for seen in [names, traits_with, inherents, fns, adts, traits, consts, aliases, inherent_impls, odd_methods] {
            seen.next_round()
        }
    }
    pub fn turn(&mut self, on: bool) {
        self.off = !on
    }
    pub fn is_off(&self) -> bool {
        self.off
    }
    pub fn list(&self) -> &[Question] {
        &self.list
    }

    #[inline(always)]
    fn note(&mut self, question: Question) {
        if !self.off {
            self.note_on(question)
        }
    }
    fn note_on(&mut self, question: Question) {
        let first = match question {
            Question::Fn(id) => self.fns.first(id.0),
            Question::Adt(id) => self.adts.first(id.0),
            Question::Trait(id) => self.traits.first(id.0),
            Question::Const(id) => self.consts.first(id.0),
            Question::Alias(id) => self.aliases.first(id.0),
            Question::InherentImpl(id) => self.inherent_impls.first(id.0),
            Question::OddMethod(name) => self.odd_methods.first(name.0),
            Question::Name(scope, space, name) if self.scope == Some(scope) => {
                self.names.first(name.0 * 3 + space as u32)
            }
            Question::TraitsWith(scope, name) if self.scope == Some(scope) => self.traits_with.first(name.0),
            Question::Inherent(head, name) => self.first_inherent(head, name),
            Question::Name(..)
            | Question::NameOfCrate(..)
            | Question::Within(..)
            | Question::TraitsWith(..)
            | Question::Qualities(_)
            | Question::Feature(_)
            | Question::Impls(..)
            | Question::IsCopy(_)
            | Question::Drops(_) => self.others.insert(question),
        };
        if first {
            self.list.push(question)
        }
    }

    fn first_inherent(&mut self, head: Head, name: Symbol) -> bool {
        let n = name.index();
        if self.heads.len() <= n {
            self.heads.resize(n + 1, None)
        }
        if self.inherents.first(name.0) {
            self.heads[n] = Some(head);
            return true;
        }
        self.heads[n] != Some(head) && self.others.insert(Question::Inherent(head, name))
    }

    // What is asked. Each has a `Question` of the same name.

    pub fn name(&mut self, from: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        self.note(Question::Name(from, space, name));
        Door::name(self.door, from, space, name)
    }
    pub fn name_of_crate(&mut self, from: ScopeId, at: u32, space: Space, name: Symbol) -> Option<Def> {
        self.note(Question::NameOfCrate(from, space, name));
        Door::name_of_crate(self.door, from, at, space, name)
    }
    /// `from`: who asks, if not the body.
    pub fn within(&mut self, from: Option<ScopeId>, module: ModuleId, space: Space, name: Symbol) -> Option<Def> {
        let from = from.or(self.scope);
        self.note(Question::Within(from, module, space, name));
        self.door.within(from, module, space, name)
    }
    /// `Door::why_unnamed`.
    #[cold]
    pub fn why_unnamed(&self, from: Option<ScopeId>, module: Option<ModuleId>, name: Tok, space: Space) -> Wrong {
        self.door.why_unnamed(from.or(self.scope), module, name.at, space, name.sym)
    }
    /// May the item `name` of the trait `of` be named as one of any type?
    pub fn is_in_scope(&mut self, of: TraitId, scope: Scopes, name: Symbol) -> bool {
        self.traits_with(scope.around, name).contains(&of)
            || scope.of_macro.is_some_and(|scope| self.traits_with(scope, name).contains(&of))
    }
    pub fn traits_with(&mut self, from: ScopeId, name: Symbol) -> &'w [TraitId] {
        self.note(Question::TraitsWith(from, name));
        self.door.traits_with(from, name)
    }
    pub fn inherent(&mut self, head: Head, name: Symbol) -> &'w [Member] {
        self.note(Question::Inherent(head, name));
        self.door.inherent(head, name)
    }
    pub fn has_odd_method(&mut self, name: Symbol) -> bool {
        self.note(Question::OddMethod(name));
        self.door.has_odd_method(name)
    }
    /// The feature that the crate would have to name for this item and has not. Its own items need none.
    pub fn feature_lacking(&mut self, item: Member) -> Option<Symbol> {
        let (unstable, item) = match item {
            Member::Fn(id) => (self.func(id).unstable, Item::Function(id)),
            Member::Const(id) => (self.const_(id).unstable, Item::Const(id)),
        };
        let scope = self.scope?;
        let feature = unstable.filter(|_| !self.door.is_own(scope, item))?;
        self.note(Question::Feature(feature));
        (!self.door.has_feature(scope, feature)).then_some(feature)
    }
    pub fn func(&mut self, id: FnId) -> &'w Func {
        self.note(Question::Fn(id));
        self.door.func(id)
    }
    pub fn adt(&mut self, id: AdtId) -> &'w Adt {
        self.note(Question::Adt(id));
        Door::adt(self.door, id)
    }
    /// One that this body has asked for before.
    pub fn adt_again(&self, id: AdtId) -> &'w Adt {
        debug_assert!(self.off || self.adts.has(id.0), "{id:?} was not noted");
        Door::adt(self.door, id)
    }
    pub fn trait_(&mut self, id: TraitId) -> &'w Trait {
        self.note(Question::Trait(id));
        Door::trait_(self.door, id)
    }
    pub fn const_(&mut self, id: ConstId) -> &'w Const {
        self.note(Question::Const(id));
        self.door.const_(id)
    }
    pub fn qualities(&mut self, id: ConstId) -> Result<Qualities, Missing> {
        self.note(Question::Qualities(id));
        self.door.qualities(id)
    }
    /// The type that this is depends on it, so that is noted already.
    pub fn needs_of_assoc(&self, id: AssocId) -> &'w [Scheme] {
        self.door.assoc(id).map_or(&[], |assoc| &assoc.clauses)
    }
    pub fn constant_term(&mut self, id: ConstId) -> Option<Ty> {
        self.note(Question::Const(id));
        self.door.constant_term(id)
    }
    /// The body names the constant, so that was noted before.
    pub fn value(&self, id: ConstId, args: &[Ty]) -> Option<Value> {
        self.door.value(id, args)
    }
    /// What it asks is noted for the constant, which is a body itself.
    pub fn value_in(
        &self,
        from: ScopeId,
        is: Unnamed,
        in_body: bool,
        text: &mut Text,
        ty: Ty,
    ) -> Result<Ty, Missing> {
        self.door.value_in(from, is, in_body, text, ty)
    }
    pub fn object_lifetime(&self, of: Defaults, param: u32) -> Option<ObjectLifetime> {
        self.door.object_lifetime(of, param)
    }
    pub fn impl_trait(&self, from: ScopeId, at: u32) -> Option<Ty> {
        self.door.impl_trait(from, at)
    }
    pub fn alias(&mut self, id: AliasId) -> &'w Alias {
        self.note(Question::Alias(id));
        self.door.alias(id)
    }
    pub fn inherent_impl(&mut self, id: ImplId) -> &'w Inherent {
        self.note(Question::InherentImpl(id));
        self.door.inherent_impl(id)
    }
    /// Belongs to the declaration of the item.
    pub fn default_of(&mut self, item: Defaults, param: u32) -> Option<Scheme> {
        self.note(match item {
            Defaults::Adt(id) => Question::Adt(id),
            Defaults::Trait(id) => Question::Trait(id),
            Defaults::Alias(id) => Question::Alias(id),
        });
        self.door.default_of(item, param)
    }
    pub fn has_impls(&mut self, of: TraitId, adt: AdtId) -> bool {
        let head = Head::Adt(adt);
        self.note(Question::Impls(of, head));
        !self.door.impls(of, Some(head)).is_empty()
    }
    /// The body relies on what somebody has found out of this type before.
    pub fn relies_on_type(&mut self, question: Question) {
        self.note(question)
    }

    // What the solver knows of declarations, for which a row of the body says less.

    pub fn names_opaque_types(&self) -> bool {
        self.door.names_opaque_types()
    }
    pub fn between_threads(&self, id: TraitId) -> Option<BetweenThreads> {
        self.door.between_threads(id)
    }
    pub fn is_auto(&mut self, id: TraitId) -> bool {
        self.note(Question::Trait(id));
        self.door.is_auto_trait(id)
    }
    pub fn told_by_bounds(&mut self, of: TraitId, item: AssocId) -> Option<Ty> {
        self.note(Question::Trait(of));
        self.door.told_by_bounds(of, item)
    }
    /// The parameters of an associated type: those of its trait, then its own.
    pub fn assoc_generics(&mut self, id: AssocId, outer: usize) -> Generics {
        if let Some(of) = self.door.trait_with(id) {
            self.note(Question::Trait(of))
        }
        self.door.generics_of_assoc(id, outer)
    }
    pub fn generics_of(&mut self, of: Defaults) -> &'w Generics {
        match of {
            Defaults::Adt(id) => self.note(Question::Adt(id)),
            Defaults::Trait(id) => self.note(Question::Trait(id)),
            Defaults::Alias(id) => self.note(Question::Alias(id)),
        }
        self.door.generics_of(of)
    }
    pub fn own_assoc_named(&self, of: TraitId, name: Symbol) -> Option<AssocId> {
        self.door.own_assoc_named(of, name)
    }
    pub fn output_of_fn(&self, of: TraitId) -> AssocId {
        self.door.output_of_fn(of)
    }
    pub fn said_of(&self, ty: Ty, out: &mut Vec<Scheme>) {
        self.door.said_of(ty, out)
    }
    /// The trait that declares it, which never changes.
    pub fn trait_of(&self, id: AssocId) -> Option<TraitId> {
        self.door.trait_with(id)
    }
    pub fn signature(&mut self, id: FnId) -> Option<&'w FnItem> {
        self.note(Question::Fn(id));
        self.door.signature(id)
    }

    // What belongs to the body, or never changes.

    pub fn global(&self) -> &'w Global {
        self.door.terms()
    }
    /// The bounds of a set in scope.
    pub fn bounds(&self, env: EnvId) -> &'w Env {
        let envs: &'w Envs = self.door.envs();
        envs.get(env)
    }
    pub fn binds_lifetimes(&self) -> bool {
        self.door.binds_lifetimes()
    }
    pub fn may_call_drop(&self, body: BodyId) -> bool {
        self.door.may_call_drop(body)
    }
    pub fn has_named_feature(&self, of: ScopeId, name: &str) -> bool {
        self.door.symbol(name).is_some_and(|name| self.door.has_feature(of, name))
    }
    pub fn asked_of_object(&self, of: TraitId) -> &'w [AssocId] {
        self.door.asked_of_object(of)
    }
    pub fn wants_no_autoref(&self, id: FnId) -> bool {
        self.door.wants_no_autoref(id)
    }
    pub fn is_structural(&self, id: AdtId) -> bool {
        self.door.is_structural(id)
    }
    pub fn lacks_features_of(&self, body: BodyId, id: FnId) -> bool {
        self.door.lacks_features_of(body, id)
    }
    pub fn body(&self, id: BodyId) -> &'w Body {
        self.door.body(id)
    }
    pub fn closure_at(&self, body: BodyId, at: u32) -> Option<ClosureItem> {
        self.door.closure_at(body, at)
    }
    pub fn new_coroutine(&self, of: Coroutine) -> CoroutineId {
        self.door.new_coroutine(of)
    }
    pub fn text(&self, name: Symbol) -> &'w str {
        self.door.text(name)
    }
    pub fn literal(&self, of: Symbol) -> Option<LiteralRead<'w>> {
        self.door.literal(of)
    }
    /// Of a token that looks like a literal.
    pub fn literal_there(&self, of: Symbol) -> LiteralRead<'w> {
        self.door.literal(of).unwrap_or(LiteralRead::Made(Literal::Bad))
    }
    pub fn symbol(&self, text: &str) -> Option<Symbol> {
        self.door.symbol(text)
    }
    pub fn lang(&self) -> &'w Lang {
        Door::lang(self.door)
    }
    pub fn krate(&self) -> CrateId {
        self.door.krate()
    }
    /// Is what is marked so closed to this body? The marks are as the crate that is compiled sees them.
    pub fn is_open(&self, mark: bool) -> bool {
        mark && self.scope.is_none_or(|scope| self.door.is_of_this_crate(scope))
    }
    pub fn is_of_this_crate(&self, of: ScopeId) -> bool {
        self.door.is_of_this_crate(of)
    }
    pub fn edition_at(&self, at: u32) -> u32 {
        self.door.edition_at(at)
    }
    pub fn edition(&self) -> u32 {
        self.door.edition()
    }
    pub fn sees_from(&self, body: BodyId) -> &'w Crates {
        self.door.sees_from(body)
    }
    pub fn auto_trait_order(&self, id: TraitId) -> u128 {
        self.door.auto_trait_order(id)
    }

    /// The associated type `name` of a trait or of one above it: with the goal of the trait that has it, for the
    /// parameters of `of`.
    pub fn assoc_named(&mut self, of: TraitId, name: Symbol) -> Option<(AssocId, Ty)> {
        self.note(Question::Trait(of));
        self.door.assoc_named(of, name)
    }
}
