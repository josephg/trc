//! What declarations say, read from their text by the reader of types that bodies use: signatures, fields, headers and
//! bounds, with their lifetimes. Parameters have the numbers that rustc gives them: those of the impl or trait, then
//! the item's own, and in each of the two lists the lifetimes first.
use super::*;
use crate::lex::{kw, Token as _};
use derust_body::index::Tape;
use derust_body::problem::{Missing, OfLifetime, Problem, Wrong};
use derust_body::ty_parse::{listed_params, Around, Declarations, Demands, Signed, Spot, TyParser};
use std::collections::HashMap;
use std::fmt::Write;

/// A declaration can't be read: why, and at which token.
pub type Unread = (Problem, u32);

/// What an item says of its parameters.
#[derive(Default, Clone)]
pub struct Header {
    pub kinds: Vec<ParamKind>,
    /// Bounds as they are written, each a goal for these parameters.
    pub clauses: Vec<Term>,
    /// See `Demands`.
    pub relaxed: Vec<Term>,
    pub implied: Vec<Term>,
    pub names: Vec<(Space, Symbol, BodyDef)>,
    /// In an impl of a trait: that trait for its type.
    pub of: Option<(ids::TraitId, Term)>,
    /// `Self`.
    pub me: Option<Term>,
}
pub struct Signature {
    pub header: Header,
    /// How many clauses of the header are those of what the fn is in.
    pub outer: usize,
    /// A pointer to it. It binds the lifetimes that each call chooses anew.
    pub pointer: Term,
    /// The parameters and, last, the result, with all lifetimes erased.
    pub parts: Vec<Term>,
    /// The names of those lifetimes, `None` where one is left out, and then of those that it does not name.
    pub late: Vec<Option<Symbol>>,
    /// The lifetimes that the opaque types in the result capture, for the inside of the pointer: each with what it is
    /// in `of_opaques`, where one that is left out is erased.
    pub captures: Vec<(Term, Term)>,
    /// Of an `async fn` the type in its text, which its future gives.
    pub gives: Option<Term>,
    /// What is said of the opaque types in the result.
    pub of_opaques: Demands,
    pub has_self: bool,
    /// `self: A`
    pub names_type_of_self: bool,
    /// How many of its parameters are `impl Trait`.
    pub unnamed: u32,
    pub spots: Spots,
}
/// How the lifetimes of a signature are written, for lints: no image has that. A late one is `Named`, behind the
/// parameters of the header.
#[derive(Default)]
pub struct Spots(pub Vec<Spot>);
/// What a trait says of one of its associated types, or an impl.
pub struct OfItem {
    pub header: Header,
    /// Its own `where`, and the bounds on its parameters.
    pub needs: Vec<Term>,
    /// What is said of it behind the `:`.
    pub bounds: Vec<Term>,
    pub relaxed: bool,
    /// Behind the `=`.
    pub value: Option<Term>,
    /// What is said of opaque types in it.
    pub of_opaques: Demands,
}

impl Header {
    fn add(&mut self, Demands { clauses, relaxed, implied, .. }: Demands) {
        self.clauses.extend(clauses);
        self.relaxed.extend(relaxed);
        self.implied.extend(implied);
    }
}

/// See `Reader::scope_of_impl`.
struct ScopeOfImpl {
    id: WrittenId,
    module: ModId,
    stage: usize,
    scope: bi::ScopeId,
}
/// Reads one declaration after the other.
pub struct Reader<'g> {
    g: &'g G,
    reader: Declarations<'g, G>,
    /// What expands the macros in them, unless the last one had some: their tokens stay where they are.
    expander: Option<crate::mac::X<'g>>,
    /// Methods without parameters of their own share the scope of their impl.
    of_impl: Option<ScopeOfImpl>,
    /// Only the memory of the last text.
    text: derust_body::token::Text,
}
impl<'g> Reader<'g> {
    pub fn new(g: &'g G) -> Self {
        Reader { g, reader: Declarations::new(g), expander: None, of_impl: None, text: Default::default() }
    }
    /// The next text, of an item in this module.
    fn begin(&mut self, module: ModId, mut of: std::ops::Range<u32>) -> Result<&Tape, Unread> {
        // What ends in a list whose last token is one with a `=` ends behind that.
        of.end += self.g.ends_list_before_sign(of.end) as u32;
        self.text.clear();
        let is_there = crate::fx::lowering::text_of_declaration(self.g, &mut self.expander, module, of, &mut self.text);
        is_there.map_err(|(missing, at)| (missing.into(), at))?;
        Ok(self.reader.begin(&mut self.text))
    }
    fn lifetime(&self, n: u32) -> Term {
        self.g.terms.make(Kind::Named(n), &[])
    }
    /// Adds parameters behind those that are there, `late` ones aside: first the lifetimes.
    fn add_params(&self, header: &mut Header, params: &[(ParamKind, Symbol, u32)], late: &[Symbol]) {
        self.names_of_lifetimes(header, params);
        let is_early = |(kind, sym, _): &&(ParamKind, Symbol, u32)| *kind == ParamKind::Lifetime && !late.contains(sym);
        let lifetimes = params.iter().filter(is_early);
        for (kind, sym, _) in lifetimes.chain(params.iter().filter(|param| param.0 != ParamKind::Lifetime)) {
            let n = header.kinds.len() as u32;
            header.kinds.push(*kind);
            header.names.push(match kind {
                ParamKind::Lifetime => (Space::Lifetimes, *sym, BodyDef::Lifetime(self.lifetime(n))),
                ParamKind::Type => (Space::Types, *sym, BodyDef::Param(n)),
                ParamKind::Const => (Space::Values, *sym, BodyDef::ConstParam(n)),
            });
        }
    }
    /// Tells which of these lifetimes have a name that is there already, or that none can have.
    fn names_of_lifetimes(&self, header: &Header, params: &[(ParamKind, Symbol, u32)]) {
        let mut known: Vec<Symbol> =
            header.names.iter().filter(|name| name.0 == Space::Lifetimes).map(|name| name.1).collect();
        for (_, sym, at) in params.iter().filter(|param| param.0 == ParamKind::Lifetime) {
            let wrong = match Door::text(self.g, *sym) {
                "'_" => OfLifetime::Placeholder,
                "'static" => OfLifetime::NoName(*sym),
                _ if known.contains(sym) => OfLifetime::Shadows(*sym),
                _ => {
                    known.push(*sym);
                    continue;
                }
            };
            self.g.note_wrong(error_with_names(self.g, (wrong.into(), *at)))
        }
    }
    /// Where the names of the declaration are looked up. `impls`: what each `impl Trait` in it stands for.
    fn scope(&self, header: &Header, module: ModId, impls: Vec<(u32, Term)>) -> bi::ScopeId {
        let mut names = header.names.clone();
        if let Some(me) = header.me {
            names.push((Space::Types, tokens::name(s::SELFTY), BodyDef::Type(Scheme { erased: me, written: me })));
        }
        let own = header.of.map(|of| TraitId::at(of.0 .0));
        // For the constants in it, whose bodies know no lifetimes.
        let of_impl = header.of.map(|(of, goal)| (of, self.g.as_written(goal).erased));
        let scope = Scope { module, blocks: vec![], names, own, of_impl, env: None, impls };
        numbers::scope_of_declaration(self.g.answers().declarations.add(|_| scope))
    }
    /// The scope of a method that has no parameters of its own: that of its impl, whose methods mostly come one after
    /// the other.
    fn scope_of_impl(&mut self, id: WrittenId, header: &Header, module: ModId) -> bi::ScopeId {
        // Scopes are counted anew at each stage.
        let stage = self.g.stage();
        let is_it = |last: &ScopeOfImpl| (last.id, last.module, last.stage) == (id, module, stage);
        if let Some(last) = self.of_impl.as_ref().filter(|last| is_it(last)) {
            return last.scope;
        }
        let scope = self.scope(header, module, vec![]);
        self.of_impl = Some(ScopeOfImpl { id, module, stage, scope });
        scope
    }
    fn read<T>(
        &mut self,
        around: (&Header, bi::ScopeId),
        at: usize,
        read: impl FnOnce(&mut TyParser<'_, 'g, G>) -> Result<T, Problem>,
    ) -> Result<T, Unread> {
        self.read_on(around, at, true, read)
    }
    /// `goes_on`: what is wrong with a part is told, and the rest read. Else the first thing that is wrong comes back.
    fn read_on<T>(
        &mut self,
        (header, scope): (&Header, bi::ScopeId),
        at: usize,
        goes_on: bool,
        read: impl FnOnce(&mut TyParser<'_, 'g, G>) -> Result<T, Problem>,
    ) -> Result<T, Unread> {
        let around = Around { scope, own_trait: header.of, known: &header.clauses };
        let read = self.reader.read(&around, at, goes_on, read);
        let wrong = self.reader.take_wrong();
        // Without a constant that is still to come, something may seem not to be there: all is read again with it.
        if !super::rows::has_put_off() {
            wrong.into_iter().for_each(|wrong| self.g.note_wrong(error_with_names(self.g, wrong)));
        }
        read
    }
    /// What the item demands in the text that has begun: `list` and `where_` are tokens of ours, or 0.
    fn add_demands(&mut self, header: &mut Header, scope: bi::ScopeId, list: u32, where_: u32) -> Result<(), Unread> {
        let place = |at: u32| (at != 0).then(|| self.reader.place_of(at));
        let (list, where_) = (place(list), place(where_));
        let read = |p: &mut TyParser<'_, 'g, G>| Ok((p.demands(None, list, where_)?, p.demands_of_unnamed(true)?));
        let (demands, of_unnamed) = self.read((header, scope), 0, read)?;
        header.add(demands);
        header.add(of_unnamed);
        Ok(())
    }

    /// The parameters of an item with these kinds, as arguments.
    pub(super) fn own_args(g: &G, kinds: &[ParamKind]) -> Vec<Term> {
        let w = &g.terms;
        let own = |(n, kind): (u32, &ParamKind)| match kind {
            ParamKind::Lifetime => w.make(Kind::Named(n), &[]),
            _ => w.make(Kind::Param(n), &[]),
        };
        (0..).zip(kinds).map(own).collect()
    }
    /// A trait for its own parameters, without its bounds.
    fn head_of_trait(&mut self, tr: TraitId) -> Result<Header, Unread> {
        let g = self.g;
        let x = &g.traits[tr];
        let mut header = Header { kinds: vec![ParamKind::Type], ..Header::default() };
        let list = (x.gt | x.lt) & !GC;
        if list != 0 {
            self.begin(x.module, list..x.tok)?;
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let own = Self::own_args(g, &header.kinds);
        header.me = Some(own[0]);
        let of = ids::TraitId(tr.bits());
        header.of = Some((of, g.terms.make(Kind::Trait(of), &own)));
        Ok(header)
    }
    /// Takes the text of a trait's header: where the bounds behind its `:` begin, its list and its `where`.
    fn begin_trait(&mut self, tr: TraitId) -> Result<[Option<usize>; 3], Unread> {
        let g = self.g;
        let x = &g.traits[tr];
        let list = (x.gt | x.lt) & !GC;
        self.begin(x.module, if list == 0 { x.tok } else { list }..g.end_of_trait_header(x))?;
        let place = |at: u32| (at != 0).then(|| self.reader.place_of(at));
        let has_supers = matches!(g.tok(x.tok).kind(), k::COLON | k::EQ);
        let supers = has_supers.then(|| self.reader.place_of(x.tok) + 1);
        let where_ = if x.is_alias() {
            g.where_behind_eq(x.tok)
        } else {
            g.where_of_header(x.tok)
        };
        Ok([supers, place(list), place(where_)])
    }
    /// A trait for its own parameters.
    pub fn of_trait(&mut self, tr: TraitId) -> Result<Header, Unread> {
        let mut header = self.head_of_trait(tr)?;
        let scope = self.scope(&header, self.g.traits[tr].module, vec![]);
        let [supers, list, where_] = self.begin_trait(tr)?;
        let supers = supers.map(|at| (header.me.expect("a trait has one"), at));
        let demands = self.read((&header, scope), 0, |p| p.demands(supers, list, where_))?;
        header.add(demands);
        Ok(header)
    }
    /// See `G::traits_above`.
    pub(super) fn traits_above(&mut self, tr: TraitId) -> Result<Vec<ids::TraitId>, Unread> {
        let header = self.head_of_trait(tr)?;
        let scope = self.scope(&header, self.g.traits[tr].module, vec![]);
        let [supers, _, where_] = self.begin_trait(tr)?;
        let me = header.me.expect("a trait has one");
        self.read((&header, scope), 0, |p| p.traits_above(me, supers, where_))
    }
    /// See `G::bound_above`.
    pub(super) fn bound_above(&mut self, tr: TraitId, n: usize) -> Result<Vec<Term>, Unread> {
        // The other bounds count only for a path like `T::Name` in this one. They may name what stands above `tr`:
        // `trait A: B where Self::Name: C`.
        match self.bound_above_with(tr, n, vec![], false) {
            Err((Problem::Wrong(derust_body::problem::Wrong::NoSuchAssocType), _)) => {
                let g = self.g;
                let others = g.bounds_around_items(tr, || Reader::new(g).params_of_trait(tr));
                self.bound_above_with(tr, n, others, true)
            }
            Err((Problem::Wrong(_), _)) => self.bound_above_with(tr, n, vec![], true),
            read => read,
        }
    }
    fn bound_above_with(
        &mut self,
        tr: TraitId,
        n: usize,
        others: Vec<Term>,
        goes_on: bool,
    ) -> Result<Vec<Term>, Unread> {
        let mut header = self.head_of_trait(tr)?;
        header.clauses = others;
        let scope = self.scope(&header, self.g.traits[tr].module, vec![]);
        let [supers, _, where_] = self.begin_trait(tr)?;
        let me = header.me.expect("a trait has one");
        self.read_on((&header, scope), 0, goes_on, |p| p.bound_above(me, supers, where_, n))
    }
    /// A trait with the bounds on its parameters that can be told without those on `Self`.
    fn params_of_trait(&mut self, tr: TraitId) -> Result<Header, Unread> {
        let mut header = self.head_of_trait(tr)?;
        let scope = self.scope(&header, self.g.traits[tr].module, vec![]);
        let [_, list, where_] = self.begin_trait(tr)?;
        header.clauses = self.read((&header, scope), 0, |p| p.demands_so_far(list, where_))?;
        Ok(header)
    }
    /// The types of the constants among the parameters of an item.
    pub(super) fn consts_of(&mut self, of: Defaults) -> Result<Vec<bi::ConstParam>, Unread> {
        let g = self.g;
        let (module, list, header) = match of {
            Defaults::Trait(tr) => {
                let tr = TraitId::at(tr.0);
                (g.traits[tr].module, g.traits[tr].gt, self.head_of_trait(tr)?)
            }
            Defaults::Adt(a) => {
                let x = &g.adts[AdtId::at(a.0)];
                (x.module, x.gt, Header::default())
            }
            Defaults::Alias(a) => {
                let x = &g.aliases[AliasId::at(a.0)];
                (x.module, x.gt, Header::default())
            }
        };
        let is_named = !header.kinds.is_empty();
        let list = list & !GC;
        self.consts_in(header, module, list, is_named)
    }
    /// `is_named`: the names in the list are in the header already.
    fn consts_in(
        &mut self,
        mut header: Header,
        module: ModId,
        list: u32,
        is_named: bool,
    ) -> Result<Vec<bi::ConstParam>, Unread> {
        self.begin(module, list..self.g.end_of_list(list))?;
        if !is_named {
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let scope = self.scope(&header, module, vec![]);
        self.read((&header, scope), 0, |p| p.const_types(0))
    }
    /// The types of the constants in these lists, of an item with this header.
    pub(super) fn consts_among(
        &mut self,
        header: &Header,
        module: ModId,
        lists: &[u32],
    ) -> Result<Vec<bi::ConstParam>, Unread> {
        let mut consts = vec![];
        for list in lists.iter().filter(|list| **list & GC != 0) {
            consts.extend(self.consts_in(header.clone(), module, *list & !GC, true)?)
        }
        Ok(consts)
    }
    /// The parameters around a constant for today's readers: the name of each, what stands for it, and the type of one
    /// that is a constant.
    pub fn rows_of_params(&mut self, c: ConstId) -> Result<Vec<(u32, Ty, Option<Ty>)>, Unread> {
        let x = &self.g.consts[c];
        let header = self.around_const(c)?;
        let of_trait = x.home.as_trait();
        let generics = self.g.generics_by(&header, x.module, of_trait, &[x.igt]);
        let mut types = crate::door::erased::Eraser::new(self.g);
        let mut all: Vec<_> = of_trait.map(|_| (s::SELFTY, t::PARAM0, None)).into_iter().collect();
        for (_, name, is) in header.names {
            let (n, of) = match is {
                BodyDef::Param(n) => (n, None),
                BodyDef::ConstParam(n) => (n, generics.const_type(n as usize)),
                _ => continue,
            };
            let of = of.map(|of| types.of(of, &mut |ty| ty)).transpose();
            let of = of.map_err(|_| (Missing::ConstantOfType.into(), x.igt & !GC))?;
            let name = tokens::old(name).expect("it stands in the text");
            all.push((name, Ty::param(n), of));
        }
        Ok(all)
    }
    /// The parameters of a trait and those of an associated type in it.
    fn head_of_item(&mut self, it: ATyId) -> Result<(Header, ModId, u32), Unread> {
        let g = self.g;
        let tr = g.trait_of(it);
        let mut header = self.head_of_trait(tr)?;
        let module = g.traits[tr].module;
        let list = match g.atys[it].gt & !GC {
            0 => g.own_life_list(it),
            list => list,
        };
        if list != 0 {
            self.begin(module, list..g.end_of_list(list))?;
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        Ok((header, module, list))
    }
    pub(super) fn consts_of_item(&mut self, it: ATyId) -> Result<Vec<bi::ConstParam>, Unread> {
        let (header, module, list) = self.head_of_item(it)?;
        let mut consts = vec![];
        let tr = self.g.trait_of(it);
        if self.g.traits[tr].gt & GC != 0 {
            consts = self.consts_of(Defaults::Trait(ids::TraitId(tr.bits())))?;
        }
        if self.g.atys[it].gt & GC != 0 {
            consts.extend(self.consts_in(header, module, list, true)?)
        }
        Ok(consts)
    }
    /// What the text of an associated type says of it, behind its `:`.
    pub(super) fn bounds_of_item(&mut self, it: ATyId) -> Result<Vec<Term>, Unread> {
        let g = self.g;
        let at = g.atys[it].tok;
        // One that stands for `impl Trait` in the result of a fn has no name to ask by.
        if g.atys[it].name == s::IMPL || at == 0 || g.tok(at) != k::COLON {
            return Ok(vec![]);
        }
        let (mut header, module, _) = self.head_of_item(it)?;
        let tr = g.trait_of(it);
        header.clauses = g.bounds_around_items(tr, || Reader::new(g).params_of_trait(tr));
        let me = self.item_itself(it, &header);
        let scope = self.scope(&header, module, vec![]);
        self.begin(module, at..g.end_of_header(at))?;
        let demands = self.read((&header, scope), 0, |p| p.demands(Some((me, 1)), None, None))?;
        Ok(demands.clauses)
    }
    fn item_itself(&self, it: ATyId, header: &Header) -> Term {
        let own = Self::own_args(self.g, &header.kinds);
        self.g.terms.make(Kind::Assoc(ids::AssocId(it.bits())), &own)
    }
    /// What parameter `param` of an item is if it is left out.
    pub(super) fn default_of(&mut self, of: Defaults, param: u32) -> Result<Option<Term>, Unread> {
        let g = self.g;
        let (module, list, me) = match of {
            Defaults::Adt(a) => (g.adts[AdtId::at(a.0)].module, g.adts[AdtId::at(a.0)].gt, None),
            Defaults::Trait(tr) => {
                let tr = TraitId::at(tr.0);
                (g.traits[tr].module, g.traits[tr].gt, Some(tr))
            }
            Defaults::Alias(a) => (g.aliases[AliasId::at(a.0)].module, g.aliases[AliasId::at(a.0)].gt, None),
        };
        let list = list & !GC;
        if list == 0 {
            return Ok(None);
        }
        let mut header = me.map(|tr| self.head_of_trait(tr)).transpose()?.unwrap_or_default();
        self.begin(module, list..g.end_of_list(list))?;
        if me.is_none() {
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let is_it = |name: &&(Space, Symbol, BodyDef)| match name.2 {
            BodyDef::Param(n) | BodyDef::ConstParam(n) => n == param,
            _ => false,
        };
        let Some((_, name, is)) = header.names.iter().find(is_it).copied() else {
            return Ok(None);
        };
        let of_const = match is {
            BodyDef::ConstParam(_) => g.listed_generics(of).const_type(param as usize),
            _ => None,
        };
        // `U = T::Type` hangs on the bounds of `T`.
        header.clauses = match (me, of) {
            (Some(tr), _) => g.bounds_around_items(tr, || Reader::new(g).params_of_trait(tr)),
            (None, Defaults::Adt(a)) => {
                let wh = g.adts[AdtId::at(a.0)].wh;
                let scope = self.scope(&header, module, vec![]);
                let mut clauses = self.read((&header, scope), 0, |p| p.demands_so_far(Some(0), None))?;
                if wh != 0 {
                    self.begin(module, wh..g.end_of_header(wh + 1))?;
                    let scope = self.scope(&header, module, vec![]);
                    clauses.extend(self.read((&header, scope), 0, |p| p.demands_so_far(None, Some(0)))?);
                    self.begin(module, list..g.end_of_list(list))?;
                }
                clauses
            }
            (None, _) => vec![],
        };
        let scope = self.scope(&header, module, vec![]);
        self.read((&header, scope), 0, |p| p.default_in(0, name, of_const))
    }
    /// An impl: its parameters, what it is for, and what it demands.
    pub fn of_impl(&mut self, im: &Impl) -> Result<Header, Unread> {
        let g = self.g;
        let mut header = Header::default();
        let list = (im.gt | im.lt) & !GC;
        let first = if list == 0 { im.ty_tok } else { list };
        let end = g.end_of_header(im.ty_tok);
        self.begin(im.module, first..end)?;
        let mut params = vec![];
        if list != 0 {
            params = listed_params(self.reader.tape(), 0).0;
        }
        self.add_params(&mut header, &params, &[]);
        // Those that are left out come behind the named ones. How many there are shows when all is read.
        let named = params.iter().filter(|param| param.0 == ParamKind::Lifetime).count() as u32;
        let scope = self.scope(&header, im.module, vec![]);
        // Not by its token: what a macro got as a whole may stand there without its brackets.
        let at = if list == 0 {
            0
        } else {
            listed_params(self.reader.tape(), 0).1
        };
        let me_at = self.reader.place_of(im.for_tok) + 1;
        let read = |p: &mut TyParser<'_, 'g, G>| {
            if im.for_tok == 0 {
                p.header_type().map(|(me, count)| ([me, me], None, count))
            } else {
                p.header_of_trait(at)
                    .map(|(me, (of, goal), count)| ([me, goal], Some(of), count))
            }
        };
        // `impl From<[u8; Self::N]> for A`: a length there is a body of its own, which has to know what `Self` is.
        let names_self = |kind| kind == derust_body::token::Kind::SelfType;
        let scope = if im.for_tok != 0 && self.reader.tape().toks.kinds(at..me_at).any(names_self) {
            let w = &g.terms;
            match self.read_on((&header, scope), me_at, false, |p| p.header_type()) {
                Ok((me, count)) => {
                    let me = Terms::new(w).open(me, &vec![w.erased(); count as usize]);
                    header.me = Some(me);
                    let inside = self.scope(&header, im.module, vec![]);
                    header.me = None;
                    inside
                }
                // It is told with the header.
                Err(_) => scope,
            }
        } else {
            scope
        };
        let from = if im.for_tok == 0 { at } else { me_at };
        let (list_at, where_at) = (list, g.where_of_header(im.ty_tok));
        let (mut both, of, left_out) = match self.read_on((&header, scope), from, false, read) {
            // The header names an associated type by a bound that comes with it: `impl<F: A> B<F::C> for D`.
            Err((Problem::Wrong(derust_body::problem::Wrong::NoSuchAssocType), _)) => {
                let place = |at: u32| (at != 0).then(|| self.reader.place_of(at));
                let (list, where_) = (place(list_at), place(where_at));
                header.clauses = self.read((&header, scope), 0, |p| p.demands_so_far(list, where_))?;
                let both = self.read((&header, scope), from, read)?;
                header.clauses.clear();
                both
            }
            Err((Problem::Wrong(_), _)) => self.read((&header, scope), from, read)?,
            read => read?,
        };
        let left_out = u32::from(left_out);
        self.name_left_out(&mut both, named, left_out);
        if left_out != 0 {
            // The types stand behind these.
            let types = header.kinds.split_off(named as usize);
            header.kinds.extend(std::iter::repeat_n(ParamKind::Lifetime, left_out as usize));
            header.kinds.extend(types);
            for (_, _, is) in &mut header.names {
                match is {
                    BodyDef::Param(n) | BodyDef::ConstParam(n) => *n += left_out,
                    _ => {}
                }
            }
        }
        header.me = Some(both[0]);
        header.of = of.map(|of| (of, both[1]));
        let scope = self.scope(&header, im.module, vec![]);
        self.add_demands(&mut header, scope, list, where_at)?;
        Ok(header)
    }
    /// Gives each of the `count` lifetimes that the header left out the number of a parameter behind the `named` ones.
    fn name_left_out(&self, terms: &mut [Term], named: u32, count: u32) {
        if count == 0 {
            return;
        }
        let w = &self.g.terms;
        let with: Vec<Term> = (0..count).map(|n| w.make(Kind::Named(named + n), &[])).collect();
        let mut ts = Terms::new(w);
        for term in terms {
            let opened = ts.open(*term, &with);
            *term = ts.map(opened, &mut |ts, part, _| match ts.kind(part) {
                Kind::Param(n) => Some(ts.make(Kind::Param(n + count), &[])),
                _ => None,
            })
        }
    }
    /// A fn, in what is `around` it.
    pub fn of_fn(&mut self, f: FnId, around: &Header) -> Result<Signature, Unread> {
        let (signature, late) = self.of_fn_with(f, around, &[])?;
        // Of one that the result names and the parameters only within an associated type, no call could say what it is.
        let w = &self.g.terms;
        let (result, params) = w.children(signature.pointer).split_last().expect("the result comes last");
        let (mut named, mut told) = (vec![], vec![]);
        self.bound_in(*result, 0, true, &mut named);
        params.iter().for_each(|ty| self.bound_in(*ty, 0, false, &mut told));
        // They are counted in the order of the parameters and the result, by which their names are found again.
        named.retain(|n| !told.contains(n));
        if named.is_empty() || late.is_empty() {
            return Ok(signature);
        }
        let mut early = vec![];
        for name in &late {
            let alone = self.of_fn_with(f, around, &[*name])?.0;
            let before = w.kind(signature.pointer);
            let (Kind::FnPointer(_, all), Kind::FnPointer(_, less)) = (before, w.kind(alone.pointer)) else {
                continue;
            };
            let (result, params) = w.children(alone.pointer).split_last().expect("the result comes last");
            let n = around.kinds.len() as u32;
            let mut is_told = false;
            let mut in_result = false;
            let is_it = |kind| kind == Kind::Named(n);
            Terms::new(w).visit(*result, &mut |part| {
                in_result |= is_it(w.kind(part));
                true
            });
            for ty in params {
                Terms::new(w).visit(*ty, &mut |part| {
                    is_told |= is_it(w.kind(part));
                    !matches!(w.kind(part), Kind::Assoc(_))
                });
            }
            if less < all && in_result && !is_told {
                early.push(*name)
            }
        }
        Ok(self.of_fn_with(f, around, &early)?.0)
    }
    /// The lifetimes in a term that the binder around it binds; `all`: also those within associated types.
    fn bound_in(&self, term: Term, depth: u16, all: bool, out: &mut Vec<u16>) {
        let w = &self.g.terms;
        let kind = w.kind(term);
        match kind {
            Kind::Bound(outwards, n) if outwards == depth => out.push(n),
            Kind::Assoc(_) if !all => {}
            _ => {
                let inside = depth + u16::from(kind.binds());
                w.children(term).iter().for_each(|part| self.bound_in(*part, inside, all, out))
            }
        }
    }
    /// `early`: those of its lifetimes that have a number, though its text does not show it. With the names of the
    /// others.
    fn of_fn_with(&mut self, f: FnId, around: &Header, early: &[Symbol]) -> Result<(Signature, Vec<Symbol>), Unread> {
        let g = self.g;
        let fun = &g.fns[f];
        let mut header = around.clone();
        (header.relaxed, header.implied) = (vec![], vec![]);
        let list = g.own_list_of_fn(fun);
        let end = if fun.body() != 0 {
            fun.body()
        } else {
            g.end_of_header(fun.sig)
        };
        let first = if list == 0 { fun.sig } else { list };
        let where_ = g.where_of_header(fun.sig);
        self.begin(fun.module, first..end)?;
        let (params_at, tape) = (self.reader.place_of(fun.sig), self.reader.tape());
        let params_end = tape.close(params_at as u32) as usize + 1;
        let result_end = if where_ == 0 {
            tape.toks.len() - 1
        } else {
            self.reader.place_of(where_)
        };
        let (params, late) = if list == 0 {
            (vec![], vec![])
        } else {
            let mut late = TyParser::<G>::late_lifetimes(tape, 0, [params_at, params_end, result_end]);
            late.retain(|name| !early.contains(name));
            (listed_params(tape, 0).0, late)
        };
        self.add_params(&mut header, &params, &late);
        let is_impl = |tok: &Tok| tok.kind == derust_body::token::Kind::Impl;
        // `<I: Iterator<Item = impl A>>` has one, too.
        let toks = &self.reader.tape().toks;
        let unnamed: Vec<u32> = toks
            .range(params_at..params_end)
            .chain(toks.range(0..params_at))
            .filter(is_impl)
            .map(|tok| tok.at)
            .collect();
        let w = &g.terms;
        let mut impls = vec![];
        for at in unnamed {
            impls.push((at, w.make(Kind::Param(header.kinds.len() as u32), &[])));
            header.kinds.push(ParamKind::Type);
        }
        // An opaque type has the parameters of its fn, but a lifetime there means nothing: those that it captures stand
        // behind them, see `with_captures`.
        let for_ever = w.make(Kind::Static, &[]);
        let own = (0..).zip(&header.kinds).map(|(n, kind)| match kind {
            ParamKind::Lifetime => for_ever,
            _ => w.make(Kind::Param(n), &[]),
        });
        let own: Vec<Term> = own.collect();
        let names_type_of_self;
        let has_self = {
            let kinds = self.reader.tape().toks.kinds(params_at + 1..params_end);
            use derust_body::token::Kind as T;
            let mut kinds = kinds.skip_while(|kind| matches!(kind, T::And | T::Lifetime | T::Mut));
            let is_self = kinds.next() == Some(T::SelfValue);
            let next = kinds.next();
            names_type_of_self = next == Some(T::Colon);
            is_self && next != Some(T::PathSep)
        };
        let unnamed = impls.len() as u32;
        let mut future = None;
        // One of a trait's fn stands for what an impl says, also if there is a body.
        for it in
            std::iter::successors(fun.opaques.get(), |it| g.atys[*it].before()).filter(|_| fun.of_trait().is_none())
        {
            let is = w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &own);
            impls.push((g.atys[it].tok, is));
            if g.atys[it].tok == fun.sig {
                future = Some(is)
            }
        }
        if let Some(tr) = fun.of_trait() {
            // In a trait it is an associated type without a name, for the parameters of the fn.
            let x = &g.traits[tr];
            let own = Self::own_args(g, &header.kinds);
            for it in x.t0.run(x.nt).filter(|it| g.atys[*it].name == s::IMPL) {
                let own = self.without_uncaptured(&header, &own, params_end..result_end, g.atys[it].tok);
                let is = w.make(Kind::Assoc(ids::AssocId(it.bits())), &own);
                impls.push((g.atys[it].tok, is));
                if g.atys[it].tok == fun.sig {
                    future = Some(is)
                }
            }
        }
        let is_opaque = !impls.is_empty() && fun.of_trait().is_none() && fun.opaques.get().is_some();
        // What is said of the result may name those that a call chooses, though no binder is around it.
        let (first, names) = (header.kinds.len() as u32, header.names.len());
        for (n, name) in (first..).zip(&late) {
            header
                .names
                .push((Space::Lifetimes, *name, BodyDef::Lifetime(self.lifetime(n))))
        }
        let scope = match fun.imp.get().filter(|_| list == 0 && impls.is_empty()) {
            Some(id) => self.scope_of_impl(id, &header, fun.module),
            None => self.scope(&header, fun.module, impls),
        };
        header.names.truncate(names);
        if list != 0 || where_ != 0 || unnamed != 0 {
            self.add_demands(&mut header, scope, list, where_)?;
        }
        let how = erased::header_of(fun);
        // Of an `unsafe fn` in the text; that of one with features is safe for its own type.
        let abi = if g.rust_call(fun) { Abi::RUST_CALL } else { how.abi };
        let how = FnHeader { safe: !fun.unsaf, abi, ..how };
        let me = header.me;
        let (Signed { pointer, names, left_out, elided }, more, of_opaques, spots) = self.read((&header, scope), params_at, |p| {
            p.shows_lifetimes(fun.asyn);
            let signed = p.signature(how, late.clone(), me)?;
            p.end_of_header()?;
            let (more, of_opaques) = (p.demands_of_unnamed(true)?, p.demands_of_unnamed(false)?);
            Ok((signed, more, of_opaques, p.take_spots()))
        })?;
        let is_late = |term: Term| match w.kind(term) {
            Kind::Bound(_, n) if (n as usize) < late.len() => self.lifetime(first + u32::from(n)),
            _ => term,
        };
        let spots = spots.into_iter().map(|spot| match elided {
            // What the bounds in the result leave out has no name there.
            Some(elided) if spot.is == w.erased() => Spot { is: is_late(elided), ..spot },
            _ => Spot { is: is_late(spot.is), ..spot },
        });
        let spots = Spots(spots.collect());
        header.add(more);
        let captures = if is_opaque {
            let result = params_end..result_end;
            self.captured(fun, result, &header, &names, &late, left_out, &of_opaques)
        } else {
            vec![]
        };
        let mut signature = Signature {
            header,
            outer: around.clauses.len(),
            pointer,
            parts: vec![],
            late: names,
            captures,
            gives: None,
            of_opaques,
            has_self,
            names_type_of_self,
            unnamed,
            spots,
        };
        // The value of a call of an `async fn` is a type without a name; what stands in the text is what that gives.
        if let Some(future) = future.filter(|_| fun.asyn) {
            let mut parts = w.children(pointer).to_vec();
            signature.gives = Some(std::mem::replace(parts.last_mut().expect("the result comes last"), future));
            signature.pointer = w.make(w.kind(pointer), &parts);
        }
        let mut terms = Terms::new(w);
        signature.parts = w.children(signature.pointer).iter().map(|part| terms.open_erased(*part)).collect();
        Ok((signature, late))
    }
    /// The arguments of the `impl Trait` at `at` in the `result` of a trait's fn. It captures all, but where there is a
    /// `use<..>`: a lifetime that this does not name means nothing.
    fn without_uncaptured(&self, header: &Header, own: &[Term], result: std::ops::Range<usize>, at: u32) -> Vec<Term> {
        use derust_body::token::Kind as T;
        let toks = &self.reader.tape().toks;
        let mut own = own.to_vec();
        let behind = result.clone().skip_while(|n| toks.at(*n) <= at);
        // Up to the next one, which has a list of its own.
        let mut mine = behind.take_while(|n| toks.kind(*n) != T::Impl);
        let Some(list) = mine.find(|n| toks.kind(*n) == T::Use && toks.kind(*n + 1) == T::Lt) else {
            return own;
        };
        let listed: Vec<Symbol> = toks
            .range(list..result.end)
            .take_while(|tok| tok.kind != T::Gt)
            .filter(|tok| tok.kind == T::Lifetime)
            .map(|tok| tok.sym)
            .collect();
        for (space, name, is) in &header.names {
            let (Space::Lifetimes, BodyDef::Lifetime(is)) = (space, is) else {
                continue;
            };
            let Kind::Named(n) = self.g.terms.kind(*is) else {
                continue;
            };
            if let Some(own) = own.get_mut(n as usize).filter(|_| !listed.contains(name)) {
                *own = self.g.terms.make(Kind::Static, &[])
            }
        }
        own
    }
    /// See `Signature::captures`. From edition 2024 on that is all lifetimes, and those of an `async fn` always;
    /// before, those that the bounds name; and where there is a `use<..>`, what stands there.
    #[allow(clippy::too_many_arguments)]
    fn captured(
        &self,
        fun: &Func,
        result: std::ops::Range<usize>,
        header: &Header,
        names: &[Option<Symbol>],
        late: &[Symbol],
        left_out: Option<Term>,
        said: &Demands,
    ) -> Vec<(Term, Term)> {
        use derust_body::token::Kind as T;
        let w = &self.g.terms;
        let (first, erased) = (header.kinds.len() as u32, w.erased());
        // All that there are, as they are within the pointer and in what is said.
        let early = (0..).zip(&header.kinds).filter(|(_, kind)| **kind == ParamKind::Lifetime);
        let mut all: Vec<(Term, Term)> = early.map(|(n, _)| (self.lifetime(n), self.lifetime(n))).collect();
        for (k, name) in (0..).zip(names) {
            let bound = w.make(Kind::Bound(0, k), &[]);
            let place = name.and_then(|name| late.iter().position(|other| *other == name));
            all.push((bound, place.map_or(erased, |n| self.lifetime(first + n as u32))))
        }
        let left_out_is = |of: &(Term, Term)| Some(of.0) == left_out;
        let toks = &self.reader.tape().toks;
        let is_list = |at: &usize| toks.kind(*at) == T::Use && toks.kind(*at + 1) == T::Lt;
        if let Some(at) = result.clone().find(is_list) {
            let listed = toks
                .range(at..result.end)
                .take_while(|tok| tok.kind != T::Gt)
                .filter(|tok| tok.kind == T::Lifetime);
            let listed: Vec<Term> = listed
                .map(|tok| {
                    let early = header.names.iter().find(|name| name.0 == Space::Lifetimes && name.1 == tok.sym);
                    let late = late.iter().position(|name| *name == tok.sym);
                    match (early, late) {
                        (Some((_, _, BodyDef::Lifetime(is))), _) => *is,
                        (_, Some(n)) => self.lifetime(first + n as u32),
                        // `'_`
                        _ => erased,
                    }
                })
                .collect();
            all.retain(|of| listed.contains(&of.1) && (of.1 != erased || left_out_is(of)));
            return all;
        }
        if fun.asyn || self.g.edition_of(fun.sig).parse().is_ok_and(|edition: u32| edition >= 2024) {
            return all;
        }
        let mut named = vec![];
        for clause in &said.clauses {
            Terms::new(w).visit(*clause, &mut |part| {
                if w.kind(part).is_lifetime() {
                    named.push(part)
                }
                true
            })
        }
        all.retain(|of| {
            if of.1 == erased {
                left_out_is(of) && named.contains(&erased)
            } else {
                named.contains(&of.1)
            }
        });
        all
    }
    /// The places of all `impl` in the result of a fn, each of which is an opaque type.
    pub fn impls_in_result(&mut self, f: FnId) -> Result<Vec<u32>, Unread> {
        let g = self.g;
        let fun = &g.fns[f];
        let first = fun.sig + g.tok(fun.sig).payload() + 1;
        let end = g.where_or_end_of_header(first);
        // A macro may write one.
        let may_be_one = |q: u32| g.tok(q) == kw(s::IMPL) || matches!(g.tok(q).kind(), k::BANG | k::MACID);
        if !(first..end).any(may_be_one) {
            return Ok(vec![]);
        }
        let tape = self.begin(fun.module, first..end)?;
        Ok(tape
            .toks
            .iter()
            .filter(|tok| tok.kind == derust_body::token::Kind::Impl)
            .map(|tok| tok.at)
            .collect())
    }
    /// An associated type of a trait, whose header is `around`.
    pub fn of_item(&mut self, it: ATyId, around: &Header) -> Result<OfItem, Unread> {
        let g = self.g;
        let x = &g.atys[it];
        let list = match x.gt & !GC {
            0 => g.own_life_list(it),
            list => list,
        };
        let module = g.traits[g.trait_of(it)].module;
        self.item_at(module, list, x.tok, around, Some(it))
    }
    /// The same of an impl whose header is `around`; its text goes on behind the name at `at`.
    pub fn of_value(&mut self, im: &Impl, at: u32, around: &Header) -> Result<OfItem, Unread> {
        let has_list = matches!(self.g.tok(at), k::LT);
        let behind = if has_list { self.g.skip_angles(at) } else { at };
        self.item_at(im.module, if has_list { at } else { 0 }, behind, around, None)
    }
    fn item_at(
        &mut self,
        module: ModId,
        list: u32,
        at: u32,
        around: &Header,
        it: Option<ATyId>,
    ) -> Result<OfItem, Unread> {
        let g = self.g;
        let mut header = around.clone();
        (header.relaxed, header.implied) = (vec![], vec![]);
        let first = if list == 0 { at } else { list };
        let sign = g.end_of_header(at);
        // `type A<T>= u8`: `at` may be behind that.
        let sign = if list != 0 && g.ends_list_before_sign(at - 1) {
            at - 1
        } else {
            sign
        };
        let is_given = g.tok(sign) == k::EQ || g.ends_list_before_sign(sign);
        let end = if is_given { g.end_of_header(sign + 1) } else { sign };
        self.begin(module, first..end)?;
        if list != 0 {
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let place = |at: u32| (at != 0).then(|| self.reader.place_of(at));
        let supers = (g.tok(at) == k::COLON).then(|| self.reader.place_of(at) + 1);
        let before = place(if is_given && sign < at {
            0
        } else {
            g.where_of_header(at)
        });
        let behind = place(if is_given { g.where_of_header(sign + 1) } else { 0 });
        let is_sign = |tok: Tok| tok.at == sign && tok.kind == derust_body::token::Kind::Eq;
        let value_at = is_given.then(|| self.reader.tape().toks.iter().position(is_sign)).flatten();
        let list = place(list);
        let me = it.map(|it| self.item_itself(it, &header));
        let w = &g.terms;
        let own = g.declared_args(&header.kinds);
        let is_here =
            |it: &ATyId| matches!(g.atys[*it].stands.get(), Stands::Impl(_)) && (first..end).contains(&g.atys[*it].tok);
        let opaques = g.own_atys().filter(is_here);
        let impls = opaques.map(|it| (g.atys[it].tok, w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &own)));
        let scope = self.scope(&header, module, impls.collect());
        let mut needs = self.read((&header, scope), 0, |p| p.demands(None, list, before))?;
        if behind.is_some() {
            header.clauses.extend(&needs.clauses);
            needs
                .clauses
                .extend(self.read((&header, scope), 0, |p| p.demands(None, None, behind))?.clauses);
        }
        header.clauses.truncate(around.clauses.len());
        header.clauses.extend(&needs.clauses);
        header.relaxed = needs.relaxed;
        let mut said = Demands::default();
        if let (Some(me), Some(at)) = (me, supers) {
            said = self.read((&header, scope), 0, |p| p.demands(Some((me, at)), None, None))?;
        }
        let read = |p: &mut TyParser<'_, 'g, G>| Ok((p.ty()?, p.demands_of_unnamed(false)?));
        let value = value_at.map(|at| self.read((&header, scope), at + 1, read)).transpose()?;
        let (value, of_opaques) = value.unzip();
        let relaxed = !said.relaxed.is_empty();
        Ok(OfItem {
            header,
            needs: needs.clauses,
            bounds: said.clauses,
            relaxed,
            value,
            of_opaques: of_opaques.unwrap_or_default(),
        })
    }
    /// The type that begins at `at`, in an item with this header.
    pub fn type_at(&mut self, header: &Header, module: ModId, at: u32) -> Result<Term, Unread> {
        let scope = self.scope(header, module, vec![]);
        self.begin(module, at..self.g.end_of_type(at))?;
        self.read((header, scope), 0, |p| p.ty())
    }
    /// The type of a constant or static: a lifetime that it leaves out is `'static`, but one of a trait or impl has to show
    /// that a path has some.
    pub fn type_of_const(&mut self, header: &Header, module: ModId, at: u32) -> Result<Term, Unread> {
        let scope = self.scope(header, module, vec![]);
        self.begin(module, at..self.g.end_of_type(at))?;
        let is_of_item = header.me.is_some();
        self.read((header, scope), 0, |p| p.type_of_const(is_of_item))
    }
    /// What a constant or static sees of the item around it.
    pub fn around_const(&mut self, c: ConstId) -> Result<Header, Unread> {
        let g = self.g;
        let x = &g.consts[c];
        if let Some(tr) = x.home.as_trait() {
            return Ok(g.header_of_trait(tr).clone());
        }
        let mut header = Header::default();
        if let Some(id) = x.imp.get() {
            let around = g.header_of_impl(id);
            (header.names, header.kinds) = (around.names.clone(), around.kinds.clone());
        }
        if x.self_ty != Ty::NONE {
            header.me = Some(x.self_ty.term());
        }
        if let Some(im) = x.home.as_impl() {
            let im = &g.timpls[im];
            let of = ids::TraitId(im.tr.bits());
            header.of = Some((of, g.terms.make(Kind::Trait(of), &g.trait_args(im.tr, &im.args))));
        }
        let mut clauses = vec![];
        g.clauses(g.bounds.slice(x.b0, x.nb as usize), &header.kinds, &mut clauses);
        header.clauses = clauses.into_iter().map(|clause| clause.written).collect();
        Ok(header)
    }
    /// What an alias stands for, for its own parameters; and what is said of opaque types in
    /// it.
    pub fn of_alias(&mut self, a: AliasId) -> Result<(Header, Term, Demands), Unread> {
        let g = self.g;
        let x = &g.aliases[a];
        let list = (x.gt | x.lt) & !GC;
        let mut header = Header::default();
        self.begin(x.module, if list == 0 { x.tok } else { list }..g.end_of_header(x.tok))?;
        if list != 0 {
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let mut impls = vec![];
        if self
            .reader
            .tape()
            .toks
            .iter()
            .any(|tok| tok.kind == derust_body::token::Kind::Impl)
        {
            let w = &g.terms;
            let own = g.declared_args(&header.kinds);
            for it in (0..g.atys.len()).map(ATyId::new).filter(|it| G::opaque(g, *it)) {
                let of_alias = matches!(g.atys[it].stands.get(), Stands::Alias);
                if of_alias && g.atys[it].tok != 0 {
                    impls.push((g.atys[it].tok, w.make(Kind::Opaque(ids::OpaqueId(it.bits())), &own)));
                }
            }
        }
        let scope = self.scope(&header, x.module, impls);
        if list != 0 {
            let where_ = Some(g.skip_angles(list)).filter(|q| g.tok(*q) == kw(s::WHERE));
            self.add_demands(&mut header, scope, list, where_.unwrap_or(0))?;
        }
        let at = self.reader.place_of(x.tok);
        let (ty, said) = self.read((&header, scope), at, |p| {
            let ty = p.type_of_alias()?;
            p.end_of_header()?;
            Ok((ty, p.demands_of_unnamed(false)?))
        })?;
        Ok((header, ty, said))
    }
    /// A struct, enum or union without its fields.
    pub fn head_of_type(&mut self, a: AdtId) -> Result<Header, Unread> {
        let g = self.g;
        let x = &g.adts[a];
        let list = (x.gt | x.lt) & !GC;
        let mut header = Header::default();
        let end = if x.wh == 0 {
            g.skip_angles(list)
        } else {
            g.end_of_header(x.wh + 1)
        };
        if list != 0 || x.wh != 0 {
            self.begin(x.module, if list == 0 { x.wh } else { list }..end)?;
        }
        if list != 0 {
            let params = listed_params(self.reader.tape(), 0).0;
            self.add_params(&mut header, &params, &[]);
        }
        let w = &g.terms;
        let own: Vec<Term> = (0..)
            .zip(&header.kinds)
            .map(|(n, kind)| match kind {
                ParamKind::Lifetime => w.make(Kind::Named(n), &[]),
                _ => w.make(Kind::Param(n), &[]),
            })
            .collect();
        header.me = Some(w.make(Kind::Adt(ids::AdtId(a.bits())), &own));
        let scope = self.scope(&header, x.module, vec![]);
        if list != 0 || x.wh != 0 {
            self.add_demands(&mut header, scope, list, x.wh)?;
        }
        Ok(header)
    }
    /// The same with the types of its fields in their order.
    pub fn of_type(&mut self, a: AdtId) -> Result<(Header, Vec<Term>), Unread> {
        let g = self.g;
        let x = &g.adts[a];
        let header = self.head_of_type(a)?;
        let scope = self.scope(&header, x.module, vec![]);
        let mut fields = vec![];
        for field in g.fields.slice(x.f0, x.nf as usize) {
            self.begin(x.module, field.tok..g.end_of_type(field.tok))?;
            fields.push(self.read((&header, scope), 0, |p| p.ty())?);
        }
        Ok((header, fields))
    }
}

impl G {
    /// See `Door::object_lifetime`. By the text alone, as types in it may have objects of the same item.
    pub(super) fn lifetime_by_bounds(&self, of: Defaults, param: u32) -> Option<ObjectLifetime> {
        let (list, supers, me) = match of {
            Defaults::Adt(a) => (self.adts[AdtId::at(a.0)].gt | self.adts[AdtId::at(a.0)].lt, None, 0),
            Defaults::Alias(a) => (self.aliases[AliasId::at(a.0)].gt | self.aliases[AliasId::at(a.0)].lt, None, 0),
            Defaults::Trait(tr) => {
                (self.traits[TraitId::at(tr.0)].gt | self.traits[TraitId::at(tr.0)].lt, Some(TraitId::at(tr.0)), 1)
            }
        };
        let list = list & !GC;
        // The names in the list: lifetimes, then the others, as they are numbered; and where the bounds of each are.
        let (mut lifetimes, mut others) = (vec![], vec![]);
        if list != 0 {
            let (mut q, mut depth, mut is_next) = (list + 1, 0, true);
            loop {
                if std::mem::take(&mut is_next) {
                    while self.tok(q) == k::HASH {
                        q = self.generic_attrs(q);
                    }
                    let token = self.tok(q);
                    match token.kind() {
                        k::LIFE => lifetimes.push(token.payload()),
                        k::KW if token == kw(s::CONST) => others.push(0),
                        _ => others.push(q + 1),
                    }
                }
                match self.tok(q).kind() {
                    k::LT => depth += 1,
                    k::SHL => depth += 2,
                    k::GT | k::GE => depth -= 1,
                    k::SHR | k::SHREQ => depth -= 2,
                    k::COMMA if depth == 0 => is_next = true,
                    k::EOF => break,
                    _ => {}
                }
                q = self.behind_tree(q);
                if depth < 0 || matches!(self.tok(q).kind(), k::GT | k::GE) && depth == 0 {
                    break;
                }
            }
        }
        // The only lifetime in the bounds whose `:` is at `q`.
        let only = |q: u32| {
            let (mut q, mut depth, mut found) = (q + 1, 0, vec![]);
            loop {
                let token = self.tok(q);
                match token.kind() {
                    k::LIFE if depth == 0 => {
                        let is_static = self.name(token.payload()) == "static";
                        let n = lifetimes.iter().position(|name| *name == token.payload());
                        found.extend(if is_static {
                            Some(ObjectLifetime::Static)
                        } else {
                            n.map(|n| ObjectLifetime::Param(n as u32 + me))
                        });
                    }
                    k::LT => depth += 1,
                    k::SHL => depth += 2,
                    k::GT | k::GE => depth -= 1,
                    k::SHR | k::SHREQ => depth -= 2,
                    k::COMMA | k::EQ | k::LC | k::SEMI if depth == 0 => break,
                    k::KW if token == kw(s::WHERE) => break,
                    k::EOF => break,
                    _ => {}
                }
                if depth < 0 {
                    break;
                }
                q = self.behind_tree(q);
            }
            found.dedup();
            match found[..] {
                [] => None,
                [one] => Some(one),
                _ => Some(ObjectLifetime::Unclear),
            }
        };
        if let (Some(tr), 0) = (supers, param) {
            let at = self.traits[tr].tok;
            let own = (self.tok(at) == k::COLON).then(|| only(at)).flatten();
            let own = own.or_else(|| self.bounds_in_where(self.where_of_header(at), kw(s::SELFTY)).and_then(only));
            let above = || {
                let is_static = |above: &ids::TraitId| {
                    above.0 != tr.bits()
                        && Door::object_lifetime(self, Defaults::Trait(*above), 0) == Some(ObjectLifetime::Static)
                };
                self.traits_above(tr).iter().any(is_static).then_some(ObjectLifetime::Static)
            };
            return own.or_else(above);
        }
        let at = *others.get((param - me).checked_sub(lifetimes.len() as u32)? as usize)?;
        (at != 0 && self.tok(at) == k::COLON).then(|| only(at)).flatten()
    }
    /// The `:` behind this name in the `where` at `q`, if that is there and has such bounds.
    fn bounds_in_where(&self, mut q: u32, name: u32) -> Option<u32> {
        while q != 0 && !matches!(self.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
            let begins = self.tok(q) == k::COMMA || self.tok(q) == kw(s::WHERE);
            if begins && self.tok(q + 1) == name && self.tok(q + 2) == k::COLON {
                return Some(q + 2);
            }
            q = self.behind_tree(q)
        }
        None
    }
    /// Where the header of an item ends that goes on at `q`: at its `{`, `;` or `=`.
    fn end_of_header(&self, q: u32) -> u32 {
        self.behind_types(q, &|token| {
            token == kw(s::WHERE)
                || matches!(token.kind(), k::COMMA | k::COLON | k::PLUS | k::BANG)
                || token == kw(s::FOR)
        })
    }
    /// The same for a trait, also one that is an alias: `trait A = B where ..;`
    fn end_of_trait_header(&self, x: &Trait) -> u32 {
        self.end_of_header(x.tok + x.is_alias() as u32)
    }
    fn where_behind_eq(&self, at: u32) -> u32 {
        self.where_of_header(at + 1)
    }
    /// Where the `where` of an item is whose header goes on at `q`, or 0.
    fn where_of_header(&self, q: u32) -> u32 {
        let at = self.behind_types(q, &|token| {
            matches!(token.kind(), k::COMMA | k::COLON | k::PLUS | k::BANG) || token == kw(s::FOR)
        });
        if self.tok(at) == kw(s::WHERE) {
            at
        } else {
            0
        }
    }
    /// `>=` or `>>=`, which in a declaration is the end of a list and a sign.
    fn ends_list_before_sign(&self, q: u32) -> bool {
        matches!(self.tok(q), k::GE | k::SHREQ)
    }
    /// Behind the list `<..>` that begins at `q`, with a `=` that is one token with its end.
    pub(super) fn end_of_list(&self, q: u32) -> u32 {
        let end = self.skip_angles(q);
        end + u32::from(matches!(self.tok(end), k::GE | k::SHREQ))
    }
    /// Where the `where` is, or the end of a header without one.
    fn where_or_end_of_header(&self, q: u32) -> u32 {
        match self.where_of_header(q) {
            0 => self.end_of_header(q),
            at => at,
        }
    }
    /// Behind the type of a field at `q`.
    pub fn end_of_type(&self, q: u32) -> u32 {
        self.behind_types(q, &|token| token.kind() == k::PLUS || token == kw(s::FOR))
    }
    /// From `q` to the first token outside of all brackets that belongs to no type, but for those that may be `within`.
    fn behind_types(&self, mut q: u32, within: &dyn Fn(u32) -> bool) -> u32 {
        let mut depth = 0;
        loop {
            let token = self.tok(q);
            match token.kind() {
                k::LT => depth += 1,
                k::SHL => depth += 2,
                k::GT => depth -= 1,
                k::SHR => depth -= 2,
                // The end of a list and the `=` behind it are one token.
                k::GE | k::SHREQ => {
                    depth -= 1 + (token.kind() == k::SHREQ) as i32;
                    if depth <= 0 {
                        return q;
                    }
                }
                k::EOF => return q,
                k::MACID => {
                    q = crate::collect::past_call(self, q);
                    continue;
                }
                _ if depth > 0 => {}
                k::LC | k::SEMI | k::RC | k::RP | k::RB => return q,
                k::COMMA | k::COLON | k::PLUS | k::EQ if !within(token) => return q,
                k::KW if token == kw(s::WHERE) && !within(token) => return q,
                _ => {}
            }
            q = self.behind_tree(q)
        }
    }
    /// The token of the `<` of a fn's own list, or 0. The row has it only if it has types.
    pub(super) fn own_list_of_fn(&self, fun: &Func) -> u32 {
        crate::fx::lifetimes::own_list(self, fun.sig)
    }
    fn name_token_of_fn(&self, fun: &Func) -> u32 {
        match self.own_list_of_fn(fun) {
            0 => fun.sig - 1,
            list => list - 1,
        }
    }
}

/// Of something that must be there for whoever asks. An error in a declaration leaves by a panic, as all such do.
pub fn read_or_fail<T>(read: Result<T, Unread>) -> T {
    read.unwrap_or_else(|unread| error_of(unread).raise())
}
fn count_of_lifetimes(kind: &str, takes: u32, given: u32) -> String {
    crate::wording::wrong_count(0, kind, "", "lifetime", (takes, takes), given).msg
}
/// What it says, with the names that it is about.
pub fn words_of(g: &G, wrong: Wrong) -> String {
    if let Wrong::OfLifetime(OfLifetime::Count { of, takes, given }) = wrong {
        let def = match of {
            Defaults::Adt(a) => return count_of_lifetimes(crate::wording::adt_kind(&g.adts[AdtId::at(a.0)]), takes, given),
            Defaults::Trait(_) => "trait",
            Defaults::Alias(_) => "type alias",
        };
        return count_of_lifetimes(def, takes, given);
    }
    let mut words = wrong.words().to_string();
    for name in wrong.names() {
        words = words.replacen('*', Door::text(g, name).trim_start_matches('\''), 1)
    }
    words
}
fn error_with_names(g: &G, unread: Unread) -> CompileError {
    let names = match unread.0 {
        Problem::Wrong(wrong) => Some(words_of(g, wrong)),
        Problem::Missing(_) => None,
    };
    let error = error_of(unread);
    match names {
        Some(msg) => CompileError { msg, ..error },
        None => error,
    }
}
fn error_of((why, at): Unread) -> CompileError {
    match why {
        Problem::Wrong(wrong) => {
            let error = CompileError::new(at, wrong.words());
            match wrong.code() {
                Some(code) => error.with_code(code),
                None => error,
            }
        }
        Problem::Missing(missing) => CompileError::not_yet(at, &format!("{missing:?} in a declaration")),
    }
}
impl G {
    /// A term of a declaration, as it is written, also with its lifetimes erased.
    pub(super) fn as_written(&self, written: Term) -> Scheme {
        Scheme { erased: Terms::new(&self.terms).erase(written), written }
    }
}

/// `-Z core=declared`: all declarations of the crate, a line for each thing that one says, with its place in the text.
/// `tests/facts/driver.rs` writes the same from what rustc has read.
pub fn report(g: &G) -> String {
    let mut out = String::new();
    let mut reader = Reader::new(g);
    let show = |term: Term| shown(g, term);
    let mut said = |what: &str, at: u32, result: Result<Vec<String>, Unread>| {
        let (line, column) = g.place(at);
        match result {
            Ok(all) => {
                for one in all {
                    _ = writeln!(out, "{what} {line}:{column} {one}");
                }
            }
            Err((why, at)) => {
                let (at_line, at_column) = g.place(at);
                _ = writeln!(out, "unread {what} {line}:{column} {why:?} at {at_line}:{at_column}");
            }
        }
    };
    let is_plain = |at: u32| at < crate::load::X0;
    let clauses = |header: &Header, from: usize| {
        let mut all: Vec<String> = header.clauses[from..].iter().map(|clause| show(*clause)).collect();
        all.sort();
        all
    };
    for a in g.own_adts() {
        let x = &g.adts[a];
        if !is_plain(x.tok) || !x.is_written() {
            continue;
        }
        let read = reader.of_type(a).map(|(header, fields)| {
            let mut all = clauses(&header, 0);
            all.extend(fields.iter().map(|field| format!("field {}", show(*field))));
            all
        });
        let list = (x.gt | x.lt) & !GC;
        let behind_name = [list, x.wh].into_iter().find(|at| *at != 0).unwrap_or(x.tok);
        said("type", behind_name - 1, read)
    }
    let mut impls: HashMap<FnId, std::rc::Rc<Header>> = HashMap::new();
    let mut unread = FxHashSet::default();
    let fns_of = |im: &Impl| {
        g.items(im)
            .iter()
            .filter(|item| dk(item.1) == d::FN)
            .map(|item| FnId::of(item.1))
    };
    for im in g.impls.all().iter().filter(|im| is_plain(im.ty_tok)) {
        match reader.of_impl(im) {
            Ok(header) => {
                let mut all = clauses(&header, 0);
                all.push(match (header.of, header.me) {
                    (Some((_, goal)), _) => format!("head {}", show(goal)),
                    (None, me) => format!("head {}", me.map_or(String::new(), show)),
                });
                said("impl", im.ty_tok, Ok(all));
                let header = std::rc::Rc::new(header);
                impls.extend(fns_of(im).map(|f| (f, header.clone())));
            }
            Err(why) => {
                said("impl", im.ty_tok, Err(why));
                unread.extend(fns_of(im));
            }
        }
    }
    for a in (g.base.aliases.row()..g.aliases.len()).map(AliasId::new) {
        let x = &g.aliases[a];
        if is_plain(x.tok) {
            let read = reader.of_alias(a).map(|(_, ty, _)| vec![format!("is {}", show(ty))]);
            said("alias", x.tok, read)
        }
    }
    let none = Header::default();
    for f in g.own_fns() {
        let fun = &g.fns[f];
        if !is_plain(fun.sig) || fun.derived() {
            continue;
        }
        let name = g.name_token_of_fn(fun);
        let of_trait = fun.of_trait().map(|tr| reader.of_trait(tr)).transpose();
        let around = match of_trait {
            Err(why) => {
                said("fn", name, Err(why));
                continue;
            }
            Ok(Some(header)) => Some(header),
            Ok(None) => None,
        };
        // One in an impl that can't be read was told with that.
        if unread.contains(&f) {
            continue;
        }
        let around = around.as_ref().or(impls.get(&f).map(|header| &**header)).unwrap_or(&none);
        let from = around.clauses.len();
        let read = reader.of_fn(f, around).map(|signature| {
            let mut all = clauses(&signature.header, from);
            // Erased, it is what the row has that is made from today's types.
            let row = si::Items::signature(g, ids::FnId(f.bits())).map(|row| row.signature.erased);
            let erased = g.as_written(signature.pointer).erased;
            let (row, erased) = (row.map_or(String::new(), show), show(erased));
            if row != erased && !fun.asyn {
                all.push(format!("ROW {row} BUT {erased}"));
            }
            all.push(format!("sig {}", show(signature.pointer)));
            all
        });
        said("fn", name, read)
    }
    out
}
fn is_unnamed(g: &G, id: ids::AssocId) -> bool {
    g.atys[ATyId::at(id.0)].name == s::IMPL
}
/// In the form that the driver for rustc has, see `Out::shown` there.
pub(super) fn shown(g: &G, term: Term) -> String {
    let w = &g.terms;
    let name = |item: ids::Item| si::Items::name(g, item);
    let how = |mutability: Mutability| (mutability == Mutability::Mut) as u8;
    let head = match w.kind(term) {
        Kind::Erased => "re".into(),
        Kind::Static => "rs".into(),
        Kind::Named(n) => format!("rp {n}"),
        Kind::Bound(outwards, n) => format!("rb {outwards}:{n}"),
        Kind::Primitive(p) => format!("p {}", p.name()),
        Kind::Adt(id) => format!("adt {}", name(ids::Item::Adt(id))),
        Kind::Array => "array".into(),
        Kind::Slice => "slice".into(),
        Kind::Ref(m) => format!("ref {}", how(m)),
        Kind::Pointer(m) => format!("ptr {}", how(m)),
        Kind::Tuple => "tup".into(),
        Kind::FnPointer(h, n) => format!("fnp {},{},{}:{n}", h.safe as u8, h.variadic as u8, h.abi.name()),
        Kind::Dyn => "dyn".into(),
        Kind::DynTrait(id, n) => format!("dt {}:{n}", name(ids::Item::Trait(id))),
        Kind::DynAssoc(id, n) => format!("dp {}:{n}", name(ids::Item::Assoc(id))),
        Kind::DynAuto(id) => format!("da {}:0", name(ids::Item::Trait(id))),
        Kind::Assoc(id) if self::is_unnamed(g, id) => return "opq".into(),
        Kind::Assoc(id) => format!("proj {}", name(ids::Item::Assoc(id))),
        // Whose arguments are others with rustc.
        Kind::Opaque(_) => return "opq".into(),
        Kind::Param(n) => format!("P {n}"),
        Kind::Value(..) => format!("cv {:x}", w.bits_of(term).expect("it is a value")),
        Kind::Trait(id) => format!("tr {}", name(ids::Item::Trait(id))),
        Kind::NotTrait(id) => format!("ntr {}", name(ids::Item::Trait(id))),
        Kind::Equal => "pj".into(),
        Kind::Outlives => "ro".into(),
        Kind::TypeOutlives => "to".into(),
        Kind::ConstHasType => "cht".into(),
        Kind::ForAll(n) => format!("for {n}"),
        Kind::Function(id) => {
            let of = match g.fn_row(id) {
                FnRow::Constructor(_, Some(variant)) => g.variants[variant].name,
                FnRow::Constructor(a, None) => g.adts[a].name,
                FnRow::Fn(f) => g.fns[f].name,
            };
            format!("fnd {}", g.name(of))
        }
        // Each side numbers these in its own way.
        Kind::Closure(_) | Kind::AsyncClosure(_) | Kind::Coroutine(_) => return "clo".into(),
        kind => format!("{kind:?}"),
    };
    let mut parts: Vec<String> = w.children(term).iter().map(|part| shown(g, *part)).collect();
    if w.kind(term) == Kind::Dyn {
        // Each has an order of its own for those of several traits.
        parts[1..].sort()
    }
    if parts.is_empty() {
        head
    } else {
        format!("{head}({})", parts.join(", "))
    }
}
