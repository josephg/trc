//! What the reader of types asks of declarations while declarations are read. No answer hangs on more of them than it
//! must: `trait A<T: B> where T::Y: ..` and `trait B<T: A>` are valid together, so neither may need all bounds of the
//! other. As in rustc there is a question for each part: which traits stand above one (names only), what a single one
//! of these bounds says, what an associated type says of itself.
use super::declared::{read_or_fail, Header, Reader, Unread};
use super::*;
use crate::lex::Token;
use std::cell::RefCell;

thread_local! {
    /// What this thread is reading, each for the one before.
    static READING: RefCell<Vec<Part>> = const { RefCell::new(vec![]) };
}
/// A part of a declaration.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Above(TraitId, usize),
    OfItem(ATyId),
    Params(TraitId),
    Fields(AdtId),
    Alias(AliasId),
    /// What the associated types in the header of an impl are.
    Header(TImplId),
    /// What an associated type is for an impl.
    Value(TImplId, ATyId),
    /// The types of the constant parameters.
    Consts(Defaults),
    /// What this parameter is if it is left out.
    Default(Defaults, u32),
    HeaderOfTrait(TraitId),
    Signature(FnId),
}
pub(super) struct Entered;
impl Drop for Entered {
    fn drop(&mut self) {
        READING.with(|all| all.borrow_mut().pop());
    }
}
/// `None`: this thread is reading just that already.
pub(super) fn enter(part: Part) -> Option<Entered> {
    READING.with(|all| {
        let mut all = all.borrow_mut();
        (!all.contains(&part)).then(|| {
            all.push(part);
            Entered
        })
    })
}

/// The tables of these answers.
pub struct Heads {
    generics: Found<Defaults, bi::Generics>,
    generics_of_assocs: Table<Box<[bi::ConstParam]>>,
    above: Table<Vec<ids::TraitId>>,
    bounds_above: Found<(TraitId, usize), Vec<Term>>,
    of_items: Table<Vec<Scheme>>,
}
impl Heads {
    pub fn new() -> Self {
        Heads {
            generics: Found::new(),
            generics_of_assocs: Table::new(),
            above: Table::new(),
            bounds_above: Found::new(),
            of_items: Table::new(),
        }
    }
}

/// `None`: this thread is reading that part already. Whoever reads as much as can be known by now, as for a constant in
/// this very part, does without what asks for it: `type A = [u8; size_of::<u8>()]; impl B for C where C: D<A> {}`.
fn enter_or_later(part: Part) -> Option<Entered> {
    let entered = enter(part);
    if entered.is_none() {
        super::rows::puts_constant_off();
    }
    entered
}
/// `None`: this thread is reading the fields of type `a` already, for a length in one of them.
pub(super) fn while_reading_fields<T>(a: AdtId, read: impl FnOnce() -> T) -> Option<T> {
    let _entered = enter(Part::Fields(a))?;
    Some(read())
}

/// Reads what an alias stands for. If it is an alias of itself, that is an error here and no wait without end.
pub(super) fn while_reading_alias<T>(g: &G, a: AliasId, read: impl FnOnce() -> T) -> T {
    let Some(_entered) = enter_or_later(Part::Alias(a)) else {
        let x = &g.aliases[a];
        let name = g.path_of(x.module);
        let line = g.place(x.tok).0;
        CompileError::new(x.tok, format!("cycle detected when expanding a type alias in `{name}`, line {line}"))
            .with_code(391)
            .raise()
    };
    read()
}

/// Reads the declaration of `name`, which stands at `at`. That a constant in it asks for all of it again is an error here, and
/// no wait without end.
pub(super) fn while_reading<T>(g: &G, part: Part, (name, at): (u32, u32), read: impl FnOnce() -> T) -> T {
    let Some(_entered) = enter(part) else {
        let msg = format!("cycle detected when reading the declaration of `{}`", g.name(name));
        CompileError::new(at, msg).with_code(391).raise()
    };
    read()
}

impl G {
    /// The traits that stand directly above a trait, in the order of the text.
    pub(super) fn traits_above(&self, tr: TraitId) -> &[ids::TraitId] {
        let read = || {
            let kept = self.kept(self.traits[tr].said, super::kept::part::ABOVE);
            kept.unwrap_or_else(|| read_or_fail(Reader::new(self).traits_above(tr)))
        };
        self.answers().heads.above.get(tr.bits(), read)
    }
    /// What the bound says by which trait `n` of these stands above `tr`, and what is said there of its associated
    /// types: goals for the parameters of `tr`.
    pub(super) fn bound_above(&self, tr: TraitId, n: usize) -> &[Term] {
        self.answers().heads.bounds_above.get((tr, n), || {
            let kept: Option<Vec<Option<Vec<Term>>>> = self.kept(self.traits[tr].said, super::kept::part::BOUNDS);
            if let Some(bound) = kept.and_then(|mut all| all.get_mut(n)?.take()) {
                return bound;
            }
            let Some(_entered) = enter(Part::Above(tr, n)) else {
                let x = &self.traits[tr];
                CompileError::new(
                    x.tok,
                    format!("cycle detected when computing the super predicates of `{}`", self.name(x.name)),
                )
                .with_code(391)
                .raise()
            };
            read_or_fail(Reader::new(self).bound_above(tr, n))
        })
    }
    /// How to come from a trait to the one that has the associated type `name`: which of the traits above to take at
    /// each step. The nearest one counts.
    fn way_to_item(&self, of: TraitId, name: u32) -> Option<(Vec<usize>, ATyId)> {
        let own = |tr: TraitId| {
            let x = &self.traits[tr];
            x.t0.run(x.nt).find(|it| self.atys[*it].name == name)
        };
        let (mut all, mut next) = (vec![(of, vec![])], 0);
        while let Some((tr, way)) = all.get(next).cloned() {
            next += 1;
            if let Some(it) = own(tr) {
                return Some((way, it));
            }
            for (n, above) in self.traits_above(tr).iter().enumerate() {
                let above = TraitId::at(above.0);
                if !all.iter().any(|(known, _)| *known == above) {
                    all.push((above, [&way[..], &[n]].concat()))
                }
            }
        }
        None
    }
    pub(super) fn item_named(&self, of: ids::TraitId, name: Symbol) -> Option<(ids::AssocId, Term)> {
        let mut tr = TraitId::at(of.0);
        let (way, it) = self.way_to_item(tr, tokens::old(name)?)?;
        let w = &self.terms;
        let mut goal = w.make(Kind::Trait(of), &Reader::own_args(self, self.trait_kinds(tr)));
        let mut terms = Terms::new(w);
        for n in way {
            let above = self.bound_above(tr, n)[0];
            let args = terms.children(goal).to_vec();
            let inside = match terms.kind(above) {
                Kind::ForAll(count) => terms.open(terms.inside_for(above), &vec![w.erased(); count as usize]),
                _ => above,
            };
            goal = Asker::new(self, Rules::Old, Mode::Check).instantiate(Scheme { erased: inside, written: inside }, &args);
            let Kind::Trait(id) = terms.kind(goal) else { return None };
            tr = TraitId::at(id.0);
        }
        Some((ids::AssocId(it.bits()), goal))
    }
    pub(super) fn listed_generics(&self, of: Defaults) -> &bi::Generics {
        self.answers().heads.generics.get(of, || {
            let kinds: Box<[ParamKind]> = match of {
                Defaults::Adt(a) => self.kinds_of_type(AdtId::at(a.0)),
                Defaults::Trait(tr) => self.trait_kinds(TraitId::at(tr.0)).into(),
                Defaults::Alias(a) => self.alias_kinds(AliasId::at(a.0)),
            };
            let consts = if kinds.contains(&ParamKind::Const) {
                let kept: Option<Vec<bi::ConstParam>> = self.kept(self.record_of(of), super::kept::part::CONSTS);
                let read = || {
                    let _entered = enter(Part::Consts(of)).unwrap_or_else(|| self.const_param_is_itself(of));
                    read_or_fail(Reader::new(self).consts_of(of))
                };
                kept.unwrap_or_else(read).into()
            } else {
                Box::default()
            };
            bi::Generics { kinds, outer: 0, unnamed: 0, consts }
        })
    }
    /// `trait A<T = Box<dyn A>>`: what a parameter is if it is left out hangs on just that.
    #[cold]
    pub(super) fn default_is_itself(&self, of: Defaults, param: u32) -> ! {
        let (item, at, header) = match of {
            Defaults::Trait(tr) => {
                let tr = TraitId::at(tr.0);
                (self.traits[tr].name, self.traits[tr].gt, self.header_of_trait(tr))
            }
            Defaults::Adt(a) => {
                let a = AdtId::at(a.0);
                (self.adts[a].name, self.adts[a].gt, self.head_of_type(a))
            }
            Defaults::Alias(a) => {
                let x = &self.aliases[AliasId::at(a.0)];
                let msg = format!("cycle detected when computing type of a parameter of `{}`", self.name(self.tok(x.tok).payload()));
                CompileError::new(x.tok, msg).with_code(391).raise()
            }
        };
        let is_it = |name: &&(Space, Symbol, BodyDef)| matches!(name.2, BodyDef::Param(n) | BodyDef::ConstParam(n) if n == param);
        let name = header.names.iter().find(is_it).map_or("_", |name| Door::text(self, name.1));
        let msg = format!("cycle detected when computing type of `{}::{name}`", self.name(item));
        CompileError::new((at & !GC) + 1, msg).with_code(391).raise()
    }
    /// `trait A<const N: dyn A>`: what may stand in the list hangs on the list.
    #[cold]
    fn const_param_is_itself(&self, of: Defaults) -> ! {
        let (name, list) = match of {
            Defaults::Trait(tr) => (self.traits[TraitId::at(tr.0)].name, self.traits[TraitId::at(tr.0)].gt),
            Defaults::Adt(a) => (self.adts[AdtId::at(a.0)].name, self.adts[AdtId::at(a.0)].gt),
            Defaults::Alias(a) => (self.tok(self.aliases[AliasId::at(a.0)].tok).payload(), self.aliases[AliasId::at(a.0)].gt),
        };
        let list = list & !GC;
        let at = (list..self.end_of_list(list)).find(|at| self.tok(*at) == kw(s::CONST)).unwrap_or(list);
        let msg = format!("cycle detected when computing type of `{}::{}`", self.name(name), self.name(self.tok(at + 1).payload()));
        CompileError::new(at, msg).with_code(391).raise()
    }
    fn alias_kinds(&self, a: AliasId) -> Box<[ParamKind]> {
        let x = &self.aliases[a];
        let lifetimes = self.lifes_of(x.lt).map(|_| ParamKind::Lifetime);
        lifetimes
            .chain(self.listed_params(false, &[x.gt]).iter().map(|param| param.1))
            .collect()
    }
    pub(super) fn generics_of_item(&self, it: ATyId, outer: usize) -> bi::Generics {
        let kinds: Box<[ParamKind]> = self.assoc_kinds(it).into();
        let consts = if kinds.contains(&ParamKind::Const) {
            let read = || read_or_fail(Reader::new(self).consts_of_item(it)).into();
            self.answers().heads.generics_of_assocs.get(it.bits(), read).clone()
        } else {
            Box::default()
        };
        bi::Generics { kinds, outer, unnamed: 0, consts }
    }
    /// What the text of an associated type says of it.
    pub(super) fn said_of_item(&self, it: ATyId) -> &[Scheme] {
        let table = &self.answers().heads.of_items;
        if let Some(row) = table.there(it.bits()) {
            return row;
        }
        // Whoever asks within it gets nothing, and reads that bound when the others are known.
        let Some(_entered) = enter(Part::OfItem(it)) else { return &[] };
        let said = read_or_fail(Reader::new(self).bounds_of_item(it));
        table.get(it.bits(), || said.into_iter().map(|goal| self.as_written(goal)).collect())
    }
    /// The bounds on the parameters of a trait, for what stands within it. Nothing while they are being read.
    pub(super) fn bounds_around_items(&self, tr: TraitId, read: impl FnOnce() -> Result<Header, Unread>) -> Vec<Term> {
        let Some(_entered) = enter(Part::Params(tr)) else { return vec![] };
        read_or_fail(read()).clauses
    }
}
