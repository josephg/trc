//! The only way out of a body: `Door` says what it can ask, and `Noted` writes down each question before it asks.

use crate::items::*;
use crate::problem::Missing;
use crate::token::{Literal, Symbol, Symbols, Tok};
use crate::types::{AssocId, Ty};
use rustc_hash::FxHashSet;
use traits::term::Global;

/// All that a body can ask about things outside of itself. Whoever implements it notes nothing: `Noted` does.
///
/// - Answers do not change while `self` is lent. A row may be made when it is first asked for.
/// - `None` and an empty list say that there is no such thing, and never that it is not known.
/// - Each thing is named once: a trait that is in scope in two ways stands in `traits_with` once.
/// - Numbers are given out by the implementation. A body only compares them.
pub trait Door: Sync {
    /// What the solver asks. It becomes `derust_traits::items::Items` with the solver of `core/traits`.
    fn solver(&self) -> &traits::world::World;

    /// What a name means in this scope and those around it, but for variables.
    fn name(&self, from: ScopeId, space: Space, name: Symbol) -> Option<Def>;
    /// What `module::name` means.
    fn within(&self, module: ModuleId, space: Space, name: Symbol) -> Option<Def>;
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
    fn alias(&self, id: AliasId) -> &Alias;
    fn inherent_impl(&self, id: ImplId) -> &Inherent;
    /// What parameter `param` is if it is left out.
    fn default_of(&self, item: Defaults, param: u32) -> Option<Ty>;
    /// By this, the auto traits of a `dyn` type are sorted.
    fn auto_trait_order(&self, id: TraitId) -> u128;

    fn body(&self, id: BodyId) -> &Body;
    fn tokens(&self, of: &std::ops::Range<u32>) -> &[Tok];
    fn symbols(&self) -> &Symbols;
    fn lang(&self) -> &Lang;
    /// Of the crate that the body belongs to.
    fn krate(&self) -> u32;
    /// By number: whether the crate sees this one.
    fn sees(&self) -> &[bool];
    fn edition(&self) -> u32;
}

/// An item whose parameters may have defaults.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Defaults {
    Adt(AdtId),
    Trait(TraitId),
    Alias(AliasId),
}

/// One thing that a body asked. A body lists all it relied on, those answered with "nothing" included.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Question {
    Name(ScopeId, Space, Symbol),
    Within(ModuleId, Space, Symbol),
    TraitsWith(ScopeId, Symbol),
    Inherent(Head, Symbol),
    OddMethod(Symbol),
    Fn(FnId),
    Adt(AdtId),
    Trait(TraitId),
    Const(ConstId),
    Qualities(ConstId),
    Alias(AliasId),
    InherentImpl(ImplId),
    /// An answer of the solver: its number.
    Answer(u32),
    /// The impls of a trait, for a question that was tried and came to nothing.
    Impls(TraitId),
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
    heads: Vec<Head>,
    fns: Seen,
    adts: Seen,
    traits: Seen,
    consts: Seen,
    aliases: Seen,
    inherent_impls: Seen,
    odd_methods: Seen,
    impls: Seen,
    answers: Seen,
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
            impls: Seen::default(),
            answers: Seen::default(),
            others: FxHashSet::default(),
        }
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
            impls,
            answers,
            ..
        } = self;
        for seen in [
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
            impls,
            answers,
        ] {
            seen.next_round()
        }
    }
    /// From here on it notes nothing.
    pub fn turn_off(&mut self) {
        self.off = true
    }
    pub fn is_off(&self) -> bool {
        self.off
    }
    pub fn list(&self) -> Vec<Question> {
        self.list.clone()
    }

    #[inline]
    fn note(&mut self, question: Question) {
        if self.off {
            return;
        }
        let first = match question {
            Question::Fn(id) => self.fns.first(id.0),
            Question::Adt(id) => self.adts.first(id.0),
            Question::Trait(id) => self.traits.first(id.0),
            Question::Const(id) => self.consts.first(id.0),
            Question::Alias(id) => self.aliases.first(id.0),
            Question::InherentImpl(id) => self.inherent_impls.first(id.0),
            Question::OddMethod(name) => self.odd_methods.first(name.0),
            Question::Impls(id) => self.impls.first(id.0),
            Question::Answer(n) => self.answers.first(n),
            Question::Name(scope, space, name) if self.scope == Some(scope) => {
                self.names.first(name.0 * 2 + space as u32)
            }
            Question::TraitsWith(scope, name) if self.scope == Some(scope) => self.traits_with.first(name.0),
            Question::Inherent(head, name) => self.first_inherent(head, name),
            Question::Name(..) | Question::Within(..) | Question::TraitsWith(..) | Question::Qualities(_) => {
                self.others.insert(question)
            }
        };
        if first {
            self.list.push(question)
        }
    }

    fn first_inherent(&mut self, head: Head, name: Symbol) -> bool {
        let n = name.index();
        if self.heads.len() <= n {
            self.heads.resize(n + 1, Head::Err)
        }
        if self.inherents.first(name.0) {
            self.heads[n] = head;
            return true;
        }
        self.heads[n] != head && self.others.insert(Question::Inherent(head, name))
    }

    // What is asked. Each has a `Question` of the same name.

    pub fn name(&mut self, from: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        self.note(Question::Name(from, space, name));
        self.door.name(from, space, name)
    }
    pub fn within(&mut self, module: ModuleId, space: Space, name: Symbol) -> Option<Def> {
        self.note(Question::Within(module, space, name));
        self.door.within(module, space, name)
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
    pub fn func(&mut self, id: FnId) -> &'w Func {
        self.note(Question::Fn(id));
        self.door.func(id)
    }
    pub fn adt(&mut self, id: AdtId) -> &'w Adt {
        self.note(Question::Adt(id));
        self.door.adt(id)
    }
    /// One that this body has asked for before.
    pub fn adt_again(&self, id: AdtId) -> &'w Adt {
        debug_assert!(self.off || self.adts.has(id.0), "{id:?} was not noted");
        self.door.adt(id)
    }
    pub fn trait_(&mut self, id: TraitId) -> &'w Trait {
        self.note(Question::Trait(id));
        self.door.trait_(id)
    }
    pub fn const_(&mut self, id: ConstId) -> &'w Const {
        self.note(Question::Const(id));
        self.door.const_(id)
    }
    pub fn qualities(&mut self, id: ConstId) -> Result<Qualities, Missing> {
        self.note(Question::Qualities(id));
        self.door.qualities(id)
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
    pub fn default_of(&mut self, item: Defaults, param: u32) -> Option<Ty> {
        self.note(match item {
            Defaults::Adt(id) => Question::Adt(id),
            Defaults::Trait(id) => Question::Trait(id),
            Defaults::Alias(id) => Question::Alias(id),
        });
        self.door.default_of(item, param)
    }
    /// The body relies on this answer of the solver.
    pub fn relies_on(&mut self, answer: u32) {
        self.note(Question::Answer(answer))
    }
    /// It relies on there being no impl that fits.
    pub fn relies_on_impls(&mut self, of: TraitId) {
        self.note(Question::Impls(of))
    }

    // What belongs to the body, or never changes.

    pub fn solver(&self) -> &'w traits::world::World {
        self.door.solver()
    }
    pub fn global(&self) -> &'w Global {
        &self.door.solver().g
    }
    pub fn body(&self, id: BodyId) -> &'w Body {
        self.door.body(id)
    }
    pub fn tokens(&self, of: &std::ops::Range<u32>) -> &'w [Tok] {
        self.door.tokens(of)
    }
    pub fn text(&self, name: Symbol) -> &'w str {
        self.door.symbols().text(name)
    }
    pub fn literal(&self, of: Symbol) -> Option<&'w Literal> {
        self.door.symbols().literal_of(of)
    }
    /// Of a token that the reader of tokens made a literal.
    pub fn literal_there(&self, of: Symbol) -> &'w Literal {
        self.door.symbols().literal(of)
    }
    pub fn symbol(&self, text: &str) -> Option<Symbol> {
        self.door.symbols().find(text)
    }
    pub fn lang(&self) -> &'w Lang {
        self.door.lang()
    }
    pub fn krate(&self) -> u32 {
        self.door.krate()
    }
    pub fn sees(&self) -> &'w [bool] {
        self.door.sees()
    }
    pub fn edition(&self) -> u32 {
        self.door.edition()
    }
    pub fn auto_trait_order(&self, id: TraitId) -> u128 {
        self.door.auto_trait_order(id)
    }

    /// The associated type `name` of a trait or of one above it: with the goal of the trait that has it, for the
    /// parameters of `of`.
    pub fn assoc_named(&mut self, of: TraitId, name: Symbol) -> Option<(AssocId, Ty)> {
        let supers = &self.trait_(of).supers;
        supers.iter().find_map(|(sup, goal)| {
            let assocs = &self.trait_(*sup).assocs;
            assocs.iter().find(|a| a.0 == name).map(|a| (a.1, *goal))
        })
    }
}
