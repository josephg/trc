//! What the reader of bodies asks.
use super::numbers::ScopeRow;
use super::*;
use crate::lex::Token as _;
use crate::side::{Context, DefinedIn};
use derust_traits::items::CoroutineKind;
use crate::waits::Once;

impl G {
    /// What today's definition `x` is for a body.
    fn body_def(&self, x: Def, space: Space) -> Option<BodyDef> {
        Some(match dk(x) {
            d::MOD => BodyDef::Module(ModuleId(di(x) as u32)),
            d::TYPE => {
                let ty = x.ty();
                match (mods(ty), self.look(self.base(ty))) {
                    (0, Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, _)) => BodyDef::Adt(ids::AdtId(a.bits())),
                    _ => BodyDef::Type(same(ty.term())),
                }
            }
            d::CTOR => BodyDef::Adt(ids::AdtId(di(x) as u32)),
            d::VARIANT => {
                let v = VariantId::of(x);
                let a = self.variants[v].adt;
                BodyDef::Variant(ids::AdtId(a.bits()), v.behind(self.adts[a].variants))
            }
            d::ALIAS => BodyDef::Alias(ids::AliasId(di(x) as u32)),
            d::FN => BodyDef::Fn(ids::FnId(di(x) as u32)),
            d::CONST => BodyDef::Const(ids::ConstId(di(x) as u32)),
            d::TRAIT if space == Space::Types => BodyDef::Trait(ids::TraitId(di(x) as u32)),
            _ => return None,
        })
    }
    /// The number of the body of `f` for the reader, or why this door can't show it.
    pub fn can_enter(&self, f: FnId) -> Result<bi::BodyId, NotShown> {
        let fun = &self.fns[f];

        if self.made_body(f).is_some() {
            return Ok(bi::BodyId(f.bits()));
        }
        match self.param_patterns(fun.sig) {
            Some(patterns) if patterns.len() == self.list(fun.params).len() + usize::from(fun.vari) => Ok(bi::BodyId(f.bits())),
            _ => Err(NotShown::ParameterText),
        }
    }
    /// Has a block within the body of `f` items of its own? Only a text for the reader says which is which.
    pub fn has_items_in_inner_block(&self, f: FnId) -> bool {
        let (fun, open) = (&self.fns[f], self.fns[f].body());
        fun.inner
            && (open + 1..self.behind_tree(open)).any(|q| self.tok(q).kind() == k::LC && self.block_at(q).is_some())
    }
    /// The scope of a block in this body that has items, which are in `block`.
    pub fn scope_of_block(&self, body: bi::BodyId, block: ModId) -> bi::ScopeId {
        self.answers().blocks_in_bodies.get(block.bits(), || {
            let Scope { module, names, own, of_impl, env, .. } = &self.entered(body).scope;
            let outer = |m: &ModId| Some(self.modules[*m].parent).filter(|m| self.modules[*m].block);
            let blocks = std::iter::successors(Some(block), outer).collect();
            Scope {
                module: *module,
                blocks,
                names: names.clone(),
                own: *own,
                of_impl: *of_impl,
                env: *env,
                impls: vec![],
            }
        });
        numbers::scope_of_block(block)
    }
    pub(super) fn scope(&self, id: bi::ScopeId) -> &Scope {
        match numbers::scope_row(id) {
            ScopeRow::Body(body) => &self.entered(body).scope,
            ScopeRow::Block(block) => {
                let made = self.answers().blocks_in_bodies.there(block.bits());
                made.expect("`scope_of_block` gave this number")
            }
            ScopeRow::Declaration(row) => self.answers().declarations.get(row),
            ScopeRow::Module(module) => {
                let made = self.answers().modules.there(module.bits());
                made.expect("`scope_of_macro` gave this number")
            }
        }
    }
    /// Where the names of items are looked up that the macro of this expansion has written, if that is a `macro`; one
    /// of `macro_rules!` leaves them to where it is called.
    pub fn scope_of_macro(&self, context: Context) -> Option<bi::ScopeId> {
        let around = |context: &Context| self.ctx(self.call_of(*context));
        std::iter::successors(Some(context), around).find_map(|context| match self.defined_in(context) {
            DefinedIn::Module(module) => {
                // The items that it has named itself in a block are in a module of their own.
                let own = self.names.get(ModId::TOP, crate::glob::BLOCK | context.0).ty;
                let own = own.is_some().then(|| ModId::of(own));
                let blocks = own.into_iter().collect();
                let key = own.unwrap_or(module);
                self.answers().modules.get(key.bits(), || Scope {
                    module,
                    blocks,
                    names: vec![],
                    own: None,
                    of_impl: None,
                    env: None,
                    impls: vec![],
                });
                Some(numbers::scope_of_module(key))
            }
            DefinedIn::Items | DefinedIn::Body(_) => None,
        })
    }
    /// The module of the items in the block that opens at `q`, if it has any.
    pub fn block_at(&self, q: u32) -> Option<ModId> {
        let named = self.names.get(ModId::TOP, crate::glob::BLOCK | q).ty;
        named.is_some().then(|| ModId::of(named))
    }
    fn entered(&self, id: bi::BodyId) -> &Entered {
        match numbers::body_row(id) {
            numbers::BodyRow::Fn(f) => self.answers().bodies.get(id.0, || self.enter(f)),
            numbers::BodyRow::Constant(row) => self.answers().constants.get(row),
        }
    }
    /// Is it one of the crate that is compiled, and not one of another crate that is read once more?
    pub fn is_own_body(&self, id: bi::BodyId) -> bool {
        self.crate_of(self.entered(id).scope.module) == self.root.peek()
    }
    /// The number of the body that is only an expression, the value of a constant or the like.
    pub fn enter_constant(&self, of: Constant) -> bi::BodyId {
        let Constant { toks, ty, module, self_ty, names, bounds, own } = of;
        let last = names.iter().filter(|x| x.1.is_param()).map(|x| x.1.param_number() + 1).max();
        // Those without a name are lifetimes, which no constant knows.
        let mut kinds = vec![ParamKind::Lifetime; last.unwrap_or(0) as usize];
        let (mut consts, mut known) = (vec![], vec![]);
        for (sym, is, of) in names {
            if is.is_param() {
                kinds[is.param_number() as usize] = ParamKind::Type
            }
            let (space, def) = match (of, is.is_param()) {
                (Some(ty), true) => {
                    let number = is.param_number();
                    kinds[number as usize] = ParamKind::Const;
                    consts.push(bi::ConstParam { number, ty: (*ty).term() });
                    (Space::Values, BodyDef::ConstParam(number))
                }
                (None, true) => (Space::Types, BodyDef::Param(is.param_number())),
                (_, false) => (Space::Types, BodyDef::Type(same((*is).term()))),
            };
            known.push((space, tokens::name(*sym), def));
        }
        known.push((Space::Lifetimes, ANY_LIFETIME, BodyDef::Lifetime(self.terms.erased())));
        if let Some(me) = self_type(self_ty) {
            let (sym, me) = (tokens::name(s::SELFTY), me.term());
            known.push((Space::Types, sym, BodyDef::Type(same(me))));
            known.push((Space::Values, sym, BodyDef::SelfCtor(me)));
        }
        let mut said = self.needs_of(bounds, &kinds);
        self.sized_params(&kinds, 0, &mut said);
        let env = self.env_of(said);
        let header = |(tr, args): (TraitId, Ty)| {
            let kind = Kind::Trait(ids::TraitId(tr.bits()));
            (ids::TraitId(tr.bits()), self.terms.make(kind, &self.trait_args(tr, &args)))
        };
        let around = || self.trait_of_impl_around(module);
        let own_scope = own.of_impl.map(|x| x.0).or(own.of_trait).or_else(around);
        let generics = bi::Generics { kinds: kinds.into(), outer: 0, unnamed: 0, consts: consts.into() };
        let of_impl = own.of_impl.map(header);
        let scope = Scope {
            module,
            blocks: vec![],
            names: known,
            own: own_scope,
            of_impl,
            env: Some(env),
            impls: vec![],
        };
        self.add_constant(toks, ty, generics, env, scope)
    }
    /// For a body that nobody has written, and that belongs to no item: what it takes and gives, and what its names
    /// mean. In its types there may be `count` parameters with these bounds, of which those in `unsized_` may lack a
    /// size.
    pub fn enter_made(
        &self,
        params: &[Ty],
        ret: Ty,
        names: &[(String, BodyDef)],
        (count, unsized_, bounds): (u32, u64, &[Bound]),
    ) -> bi::BodyId {
        let known = |(name, is): &(String, BodyDef)| {
            let sym = self.syms.find(name).or_else(|| self.new_name(name)).expect("it is a name");
            (Space::Values, tokens::name(sym), *is)
        };
        let scope = Scope {
            module: self.core.peek().first,
            blocks: vec![],
            names: names.iter().map(known).collect(),
            own: None,
            of_impl: None,
            env: None,
            impls: vec![],
        };
        let kinds = vec![ParamKind::Type; count as usize];
        let mut said = vec![];
        self.clauses(bounds, &kinds, &mut said);
        self.sized_params(&kinds, unsized_, &mut said);
        let env = self.env_of(said);
        let generics = bi::Generics { kinds: kinds.into(), ..Default::default() };
        let params = params.iter().map(|ty| bi::Param { pattern: 0..0, ty: same((*ty).term()) });
        self.add_body(bi::Owner::Fn, params.collect(), 0..0, ret, generics, env, scope)
    }
    fn add_constant(
        &self,
        toks: std::ops::Range<u32>,
        ty: Ty,
        generics: bi::Generics,
        env: ids::EnvId,
        scope: Scope,
    ) -> bi::BodyId {
        self.add_body(bi::Owner::Const, vec![], toks, ty, generics, env, scope)
    }
    #[allow(clippy::too_many_arguments)]
    fn add_body(
        &self,
        owner: bi::Owner,
        params: Vec<bi::Param>,
        toks: std::ops::Range<u32>,
        ty: Ty,
        generics: bi::Generics,
        env: ids::EnvId,
        scope: Scope,
    ) -> bi::BodyId {
        let row = |number| Entered {
            body: bi::Body {
                owner,
                is_unsafe: false,
                scope: bi::ScopeId(number),
                toks,
                params,
                ret: same(ty.term()),
                coroutine: None,
                env,
                outlives: vec![],
                generics,
                own_trait: scope.of_impl,
                own: vec![],
                aliases: vec![],
                closures: vec![],
            },
            scope,
            said: Once::new(),
        };
        numbers::of_constant(self.answers().constants.add(|n| row(numbers::of_constant(n).0)))
    }
    /// The opaque types in the result of a fn, whose body says what is behind them.
    pub(super) fn own_opaques(&self, fun: &Func) -> Vec<ATyId> {
        let all = std::iter::successors(fun.opaques.get(), |it| self.atys[*it].before());
        let is_own = |it: ATyId| match self.atys[it].stands.get() {
            Stands::Result => Some(it),
            // That of an alias, or of an associated type of the impl.
            Stands::Defines(of) => Some(of),
            Stands::Alias | Stands::Impl(_) | Stands::DefinesNone => None,
        };
        all.filter_map(is_own).collect()
    }
    /// The opaque type of an alias that has no parameters.
    fn alias_alone(&self, it: ATyId) -> Option<Term> {
        let row = &self.atys[it];
        let is_alone = matches!(row.stands.get(), Stands::Alias) && row.alias.is_none();
        is_alone.then(|| self.terms.make(Kind::Opaque(ids::OpaqueId(it.bits())), &[]))
    }
    /// The result of a fn as its body sees it. In a trait an `impl Trait` there is an associated type, which an impl
    /// may give another value; for the body that stands in the trait it is an opaque type.
    pub(super) fn result_in_body(&self, ret: Term, fun: &Func, own: &[ATyId]) -> Term {
        if own.is_empty() || fun.of_trait().is_none() {
            return ret;
        }
        Terms::new(&self.terms).map(ret, &mut |terms, part, _| {
            let Kind::Assoc(id) = terms.kind(part) else { return None };
            let of_body = self.atys[ATyId::at(id.0)].defines.get().filter(|it| own.contains(it))?;
            let args = terms.children(part).to_vec();
            Some(terms.make(Kind::Opaque(ids::OpaqueId(of_body.bits())), &args))
        })
    }
    /// The type of the value of an `async` fn, or of the items of a `gen` fn, by its result as the body
    /// sees it: `impl Future<Output = T>`.
    fn value_of_async(&self, ret: Term) -> Term {
        let id = match self.terms.kind(ret) {
            Kind::Opaque(id) => id,
            // Something is wrong in its declaration, which is told there.
            Kind::Error => return ret,
            other => unreachable!("its result is opaque, not {other:?}"),
        };
        let future = &self.atys[ATyId::at(id.0)];
        let bounds = self.bounds.slice(future.b0, future.nb as usize);
        let output = bounds.last().expect("a future has bounds");
        self.item_in(*output).expect("it says what the output is").2.term()
    }
    fn enter(&self, f: FnId) -> Entered {
        let fun = self.with_signature(f);
        let row = Door::func(self, ids::FnId(f.bits()));
        let term = |ty: Ty| ty.term();
        let derived = fun.home.as_impl().filter(|_| fun.derived()).map(|i| self.type_derived(i));
        let mut names = match derived {
            _ if self.has_text(f) => Self::names_in(&self.signature_of_fn(f).header),
            Some(a) => Self::names_in(self.head_of_type(a)),
            None => vec![],
        };
        names.extend(self.lifetimes_in(f));
        let made = self.made_body(f);
        for (name, is) in made.iter().flat_map(|made| &made.names) {
            let sym = self.syms.find(name).or_else(|| self.new_name(name)).expect("it is a name");
            names.push((Space::Values, tokens::name(sym), *is));
        }
        let me = if fun.of_trait().is_some() {
            Some(t::PARAM0)
        } else if matches!(fun.code.get(), FnCode::Constructor(_)) {
            Some(fun.ret)
        } else {
            self_type(fun.self_ty)
        };
        if let Some(me) = me {
            let (sym, me) = (tokens::name(s::SELFTY), term(me));
            // With its lifetimes, for who asks how a type is written.
            let said = if fun.of_trait().is_none() {
                self.all_said(f)
            } else {
                None
            };
            let written = said.and_then(|said| said.me);
            let is = written.map(|written| self.as_written(written)).filter(|is| is.erased == me);
            names.push((Space::Types, sym, BodyDef::Type(is.unwrap_or(same(me)))));
            names.push((Space::Values, sym, BodyDef::SelfCtor(me)));
        }
        let own_impl = fun.home.as_impl().map(|i| &self.timpls[i]);
        // Bounds in scope, with all that stands above them.
        let mut said = row.needs.clone();
        self.sized_params(&row.generics.kinds, self.relaxed_params(f), &mut said);
        let env = self.env_of(said);
        // What stands for the arguments behind the parameters of a C fn is a parameter, too.
        let rest = fun.vari.then(|| same(self.lang_ty(La::VALIST).term()));
        let types = row.params.iter().map(|ty| same(*ty)).chain(rest);
        // The patterns of a made body come with its text.
        let patterns = match &made {
            Some(made) => vec![0..0; made.params.len()],
            None => self.param_patterns(fun.sig).expect("`can_enter` comes first"),
        };
        let params = patterns
            .into_iter()
            .zip(types)
            .map(|(pattern, ty)| bi::Param { pattern, ty })
            .collect();
        let open = fun.body();
        let end = if made.is_some() { open } else { self.behind_tree(open) };
        let opaques = self.own_opaques(fun);
        let ret = self.result_in_body(row.ret, fun, &opaques);
        let body = bi::Body {
            owner: bi::Owner::Fn,
            is_unsafe: fun.unsaf && !fun.feat,
            scope: bi::ScopeId(f.bits()),
            toks: open..end,
            params,
            ret: same(ret),
            coroutine: fun.asyn.then(|| {
                let kind = match self.flow_of(fun) {
                    CloKind::Gen => CoroutineKind::Gen,
                    CloKind::AsyncGen => CoroutineKind::AsyncGen,
                    _ => CoroutineKind::Async,
                };
                let given = if self.has_text(f) {
                    self.given_by_fn(f)
                } else {
                    None
                };
                let given = given.map(|given| self.result_in_body(given, fun, &opaques));
                (kind, same(given.unwrap_or_else(|| self.value_of_async(ret))))
            }),
            env,
            outlives: vec![],
            generics: bi::Generics {
                kinds: row.generics.kinds.clone(),
                outer: row.generics.outer,
                unnamed: 0,
                consts: row.generics.consts.clone(),
            },
            own_trait: own_impl.map(|im| (ids::TraitId(im.tr.bits()), self.header_of(im))),
            own: opaques.iter().map(|it| Own::Opaque(ids::OpaqueId(it.bits()))).collect(),
            aliases: opaques.iter().filter_map(|it| self.alias_alone(*it)).collect(),
            closures: vec![],
        };
        let of_impl = body.own_trait;
        // Those within it have scopes of their own.
        let blocks = self.block_at(open).into_iter().collect();
        let is_alone = me.is_none();
        let around = || is_alone.then(|| self.trait_of_impl_around(fun.module)).flatten();
        let own = own_impl.map(|im| im.tr).or(fun.of_trait()).or_else(around);
        Entered {
            body,
            scope: Scope { module: fun.module, blocks, names, own, of_impl, env: Some(env), impls: vec![] },
            said: Once::new(),
        }
    }
    fn said_in_body(&self, f: FnId) -> Option<SaidOfBody> {
        let said = self.all_said(f)?;
        let mut known = self.schemes(said.clauses);
        self.sized_params(said.kinds, self.relaxed_params(f), &mut known);
        let env = self.env_of(known);
        Some(SaidOfBody {
            kinds: said.kinds.to_vec(),
            clauses: said.clauses.to_vec(),
            me: said.me,
            of: said.of,
            pointer: said.pointer,
            late: said.late.to_vec(),
            gives: said.gives,
            env,
        })
    }
    fn constructor_row(&self, a: AdtId, v: Option<VariantId>) -> bi::Func {
        let own = Door::adt(self, ids::AdtId(a.bits()));
        let n = v.map_or(0, |v| v.behind(self.adts[a].variants));
        let kinds = own.generics.kinds.clone();
        bi::Func {
            name: tokens::name(v.map_or(self.adts[a].name, |v| self.variants[v].name)),
            params: own.variants[n as usize].fields.iter().map(|f| f.ty.erased).collect(),
            ret: self.declared_type(a),
            receiver: bi::Receiver::None,
            container: bi::Container::Constructor(ids::AdtId(a.bits()), n),
            within: None,
            variadic: false,
            is_promotable: false,
            consts_as_args: Box::default(),
            is_unsafe: false,
            has_features: false,
            was_safe: false,
            needs: own.needs.clone(),
            sized: self.sized_numbers(&kinds, self.relaxed_type(a)),
            generics: bi::Generics { kinds, outer: 0, unnamed: 0, consts: own.generics.consts.clone() },
            unstable: None,
        }
    }
    /// The trait of an impl with its arguments.
    fn header_of(&self, im: &TImpl) -> Term {
        let kind = Kind::Trait(ids::TraitId(im.tr.bits()));
        self.terms.make(kind, &self.trait_args(im.tr, &im.args))
    }
}

/// In the scope of a constant: whatever lifetime is named may be one of the item around it, as nobody has listed these.
const ANY_LIFETIME: Symbol = Symbol(u32::MAX);

/// Of a row that has a type of `Self`, or says that it has none.
fn self_type(of_row: Ty) -> Option<Ty> {
    (of_row != Ty::NONE).then_some(of_row)
}
/// The rows of one of today's lists that lead from one to the next: each number is one more than the row's, and 0 ends
/// the list.
fn chain(first: u32, next: impl Fn(u32) -> u32) -> impl Iterator<Item = u32> {
    let row = |i: u32| (i > 0).then_some(i);
    std::iter::successors(row(first), move |i| row(next(*i)))
}

/// Why the reader isn't shown a body.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NotShown {
    /// Such items are there for one block only, and the reader asks for names without saying where it is.
    ItemsInInnerBlock,
    /// The patterns of its parameters can't be told apart.
    ParameterText,
}

/// The expression that gives a constant, a length or the like its value, and what it sees of the item around it.
pub struct Constant<'a> {
    pub toks: std::ops::Range<u32>,
    pub ty: Ty,
    pub module: ModId,
    /// `NONE`: it has no `Self`.
    pub self_ty: Ty,
    /// The parameters: name, what stands for it, and of a constant its type.
    pub names: &'a [(u32, Ty, Option<Ty>)],
    pub bounds: &'a [Bound],
    pub own: Around,
}
/// The trait that a constant belongs to.
#[derive(Clone, Copy, Default)]
pub struct Around {
    pub of_trait: Option<TraitId>,
    /// That of its impl, with its arguments.
    pub of_impl: Option<(TraitId, Ty)>,
}

/// A body, and where the names in it are looked up.
pub struct Entered {
    body: bi::Body,
    scope: Scope,
    /// What the text of a fn says, for a borrow checker: hardly any other asks.
    said: Once<Option<SaidOfBody>>,
}
/// The signature of a fn and what it demands with all lifetimes, and types by the numbers that they have in the body.
struct SaidOfBody {
    kinds: Vec<ParamKind>,
    clauses: Vec<Term>,
    me: Option<Term>,
    of: Option<Term>,
    pointer: Term,
    late: Vec<Option<Symbol>>,
    gives: Option<Term>,
    env: ids::EnvId,
}
/// Where names are looked up in a body, or in a block of it.
pub struct Scope {
    pub(super) module: ModId,
    /// The blocks around it that have items, from the inside.
    pub(super) blocks: Vec<ModId>,
    /// Parameters and `Self`.
    pub(super) names: Vec<(Space, Symbol, BodyDef)>,
    /// The trait that it is in, or that its impl is of.
    pub(super) own: Option<TraitId>,
    /// The trait that its impl is of, and that with its arguments: for `Self::Name`.
    pub(super) of_impl: Option<(ids::TraitId, Term)>,
    /// What holds for the parameters.
    pub(super) env: Option<ids::EnvId>,
    /// Of a declaration: what the `impl Trait` at each of these tokens stands for.
    pub(super) impls: Vec<(u32, Term)>,
}
impl Scope {
    fn innermost(&self) -> ModId {
        self.blocks.first().copied().unwrap_or(self.module)
    }
}
/// Who asks for the traits with an item of this name. All bodies of a module do so together, unless one has items in
/// it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum WithName {
    InModule(ModId, Option<TraitId>, Symbol),
    InBody(bi::ScopeId, Symbol),
}

impl G {
    /// The feature that an attribute `unstable` names.
    fn feature_of(&self, attribute: Option<(u32, u32)>) -> Option<Symbol> {
        // There it is a text.
        let token = crate::stability::feature_named(self, attribute?)?;
        let text = crate::lex::str_bytes(self.lit(token.payload()), 0);
        let name = std::str::from_utf8(&text).ok()?;
        self.syms.find(name).or_else(|| self.new_name(name)).map(tokens::name)
    }
    fn needs_of(&self, l: &[Bound], kinds: &[ParamKind]) -> Vec<Scheme> {
        let mut out = vec![];
        self.clauses(l, kinds, &mut out);
        out
    }
    /// Do the globs of a module give different things for a name that it does not have itself?
    pub(super) fn gives_several(&self, m: ModId, sym: u32, ns: usize) -> bool {
        self.modules[m].globs != 0 && self.clash(m, sym, ns)
    }
    /// A trait that module `m` has by `use a::*;` is not in scope if its name means something else there, or another
    /// trait of this name comes by a glob before.
    fn is_hidden_trait(&self, m: ModId, tr: TraitId) -> bool {
        let mark = SCOPE | tr.bits();
        // Not what the module names itself, or, if it is a block, what stands around it.
        if self.modules[m].globs == 0 || self.names.get(m, mark).ty.is_some() || self.lookup(m, mark, 0).is_none() {
            return false;
        }
        let (name, def) = (self.traits[tr].name, mkdef(d::TRAIT, tr.bits()));
        let own = self.names.get(m, name).ty;
        let hides = if own.is_some() { own } else { self.first_glob(m, name) };
        let is_other = own.is_some() || dk(hides) == d::TRAIT;
        is_other && hides != def && !self.renamed_glob(m, tr, &mut vec![])
    }
    fn trait_of_scope(&self, of: &Scope, tr: TraitId) -> bool {
        let seen = |m: ModId| self.scoped(m, SCOPE | tr.bits(), 0).is_some() && !self.is_hidden_trait(m, tr);
        // `Copy` and `Clone` stand at the front, and all modules see them by the prelude.
        tr <= CLONE && !self.bare(of.module)
            || Some(tr) == of.own
            || seen(of.module)
            || of.blocks.iter().any(|m| seen(*m))
            // An alias brings the traits that it names.
            || self.stands.iter().any(|(named, alias)| *named == tr && self.trait_of_scope(of, *alias))
    }
}

impl G {
    /// See `numbers::LIBRARY`.
    pub(super) fn crate_of_impl(&self, is_own: bool, module: ModId) -> ids::CrateId {
        if is_own {
            return numbers::crate_number(true);
        }
        if self.in_lib(module) {
            return numbers::LIBRARY;
        }
        let root = self.crate_of(module);
        let of = self.crates.iter().position(|krate| krate.root == root);
        of.map_or(numbers::crate_number(false), numbers::other_crate)
    }
}

impl Door for G {
    fn name(&self, from: bi::ScopeId, space: Space, name: Symbol) -> Option<BodyDef> {
        let scope = self.scope(from);
        if space == Space::Lifetimes {
            // Only declarations have some, and items none.
            let is_it = |n: &&(Space, Symbol, BodyDef)| n.0 == space && (n.1 == name || n.1 == ANY_LIFETIME);
            return scope.names.iter().rev().find(is_it).map(|n| n.2);
        }
        let sym = tokens::old(name)?;
        let ns = space as usize;
        // Items of the body hide its parameters.
        for m in &scope.blocks {
            let x = self.lookup(*m, sym, ns);
            if x.is_some() {
                return self.body_def(x, space);
            }
        }
        if let Some(own) = scope.names.iter().rev().find(|n| n.0 == space && n.1 == name) {
            return Some(own.2);
        }
        // The same names stand in the bodies of a module again and again, and may come from far by `use a::*;`.
        let named = self.answers().names.get((scope.module, ns as u32, sym), || {
            let x = self.first(scope.module, sym, ns);
            // Within blocks and up to the module, the innermost that has the name counts, and all its globs have to
            // agree.
            let around = |m: &ModId| self.modules[*m].block.then(|| self.modules[*m].parent);
            let there = std::iter::successors(Some(scope.module), around).find(|m| self.lookup(*m, sym, ns).is_some());
            (!there.is_some_and(|m| self.gives_several(m, sym, ns))).then_some(x)
        });
        let x = (*named)?;
        if x.is_none() && space == Space::Values && sym == s::SELFTY {
            return self.outer_constructor(from);
        }
        self.body_def(x, space)
    }
    fn name_of_crate(&self, from: bi::ScopeId, at: u32, space: Space, name: Symbol) -> Option<BodyDef> {
        let module = self.scope(from).module;
        self.body_def(self.colons(module, at, tokens::old(name)?, space as usize), space)
    }
    fn within(&self, from: Option<bi::ScopeId>, module: ModuleId, space: Space, name: Symbol) -> Option<BodyDef> {
        let sym = tokens::old(name)?;
        let m = ModId::at(module.0);
        let x = match sym {
            s::SUPER => self.up(m.def()),
            s::SELF => m.def(),
            _ => {
                let from = from.map_or(m, |from| self.scope(from).innermost());
                let (x, seen_in) = self.lookup_vis(m, sym, space as usize, from);
                if x.is_none() || !self.sees(seen_in, from) || self.gives_several(m, sym, space as usize) {
                    return None;
                }
                x
            }
        };
        self.body_def(x, space)
    }
    fn why_unnamed(
        &self,
        from: Option<bi::ScopeId>,
        module: Option<ModuleId>,
        at: u32,
        space: Space,
        name: Symbol,
    ) -> derust_body::problem::Wrong {
        self.why_nothing_is_named(from, module, at, space, name)
    }
    fn traits_with(&self, from: bi::ScopeId, name: Symbol) -> &[ids::TraitId] {
        let t = self.answers();
        let scope = self.scope(from);
        let key = if scope.blocks.is_empty() {
            WithName::InModule(scope.module, scope.own, name)
        } else {
            WithName::InBody(from, name)
        };
        t.in_scope.get(key, || {
            let Some(sym) = tokens::old(name) else { return vec![] };
            let mut l = vec![];
            for i in chain(self.first_item(sym), |i| self.next_item(i)) {
                let tr = self.titems[i as usize - 1].tr;
                let id = ids::TraitId(tr.bits());
                if !l.contains(&id) && self.trait_of_scope(scope, tr) {
                    l.push(id);
                }
            }
            l
        })
    }
    fn inherent(&self, head: Head, name: Symbol) -> &[Member] {
        let t = self.answers();
        t.inherent.get((head, name), || {
            let Some(sym) = tokens::old(name) else { return vec![] };
            let owner = match head {
                Head::Primitive(p) => Some(type_of(p)),
                Head::Adt(a) => Some(self.adts[AdtId::at(a.0)].ty),
                Head::Array => Some(t::UNIT),
                Head::Slice => Some(t::NEVER),
                Head::Pointer(Mutability::Not) => Some(t::PARAM0),
                Head::Pointer(Mutability::Mut) => Some(Ty::param(1)),
                Head::Dyn(Some(tr)) => {
                    Some(self.dyn_owner(Some(TraitId::at(tr.0))))
                }
                _ => None,
            };
            let Some(owner) = owner else { return vec![] };
            let mut l = vec![];
            let mut add = |x: Def| match dk(x) {
                d::FN => {
                    l.push(Member::Fn(ids::FnId(FnId::of(x).bits())));
                }
                d::CONST => {
                    l.push(Member::Const(ids::ConstId(ConstId::of(x).bits())));
                }
                _ => {}
            };
            let x = self.names.get(Owner::of_type(owner), sym).val;
            if dk(x) == d::CANDS {
                let row = |i: u32| self.cands[i as usize - 1];
                chain(di(x) as u32 + 1, |i| row(i).next).for_each(|i| add(row(i).def));
            } else {
                add(x);
            }
            l
        })
    }
    fn has_odd_method(&self, name: Symbol) -> bool {
        tokens::old(name).is_some_and(|s| self.marks_of(s) & ODD != 0)
    }

    fn func(&self, id: ids::FnId) -> &bi::Func {
        let t = self.answers();
        t.body_fns.get(id.0, || {
            let f = match self.fn_row(id) {
                FnRow::Fn(f) => f,
                FnRow::Constructor(a, v) => return self.constructor_row(a, v),
            };
            let x = self.with_signature(f);
            let of_trait = x.of_trait();
            let mut generics = match x.home.as_impl().filter(|_| x.derived()) {
                Some(i) => bi::Generics { kinds: self.kinds_of_type(self.type_derived(i)), ..Default::default() },
                None if self.has_text(f) => {
                    self.generics_by(&self.signature_of_fn(f).header, x.module, of_trait, &[if of_trait.is_some() { 0 } else { x.igt }, x.gt])
                }
                None => bi::Generics::default(),
            };
            // Those that stand for `impl Trait` come behind the others.
            if self.has_text(f) {
                generics.unnamed = self.signature_of_fn(f).unnamed as usize
            } else {
                let missing = (x.np as usize).saturating_sub(generics.kinds.len());
                generics.unnamed = missing;
                generics.kinds = generics.kinds.iter().copied().chain(vec![ParamKind::Type; missing]).collect();
            }
            generics.outer = x.nig as usize;
            let kinds = &generics.kinds;
            let mut needs = vec![];
            if let Some(tr) = of_trait {
                let (_, me) = self.header_of_trait(tr).of.expect("it has its own goal");
                needs.push(self.as_written(me));
            }
            if self.has_text(f) {
                needs.extend(self.demands_of_fn(f))
            } else {
                self.clauses(self.bounds.slice(x.b0, x.nb as usize), kinds, &mut needs)
            }
            let term = |ty: Ty| ty.term();
            let (params, ret) = if self.has_text(f) {
                let mut types = self.signature_of_fn(f).parts.clone();
                let ret = types.pop().expect("the result comes last");
                (types, ret)
            } else {
                (self.list(x.params).iter().map(|ty| term(*ty)).collect(), term(x.ret))
            };
            let own = if of_trait.is_some() {
                Some(t::PARAM0)
            } else {
                self_type(x.self_ty)
            };
            let receiver = match self.list(x.params).first() {
                Some(p) if x.has_self && own.is_some() => {
                    if Some(*p) == own {
                        bi::Receiver::Value
                    } else if mods(*p) != 0 && self.deref(*p).0 <= MUTREF && Some(self.deref(*p).1) == own {
                        bi::Receiver::Ref { mutable: self.deref(*p).0 == MUTREF }
                    } else {
                        bi::Receiver::Other
                    }
                }
                _ => bi::Receiver::None,
            };
            let container = match x.home.get() {
                Home::Trait(tr) => bi::Container::Trait(ids::TraitId(tr.bits())),
                Home::Impl(i) => bi::Container::Impl(ids::ImplId(i.bits())),
                Home::Own if self_type(x.self_ty).is_some() => bi::Container::Impl(numbers::impl_of_fn(f)),
                Home::Own => bi::Container::None,
            };
            let attribute = |name| (f < self.base.fns).then(|| crate::stability::fn_attr(self, f, name)).flatten();
            bi::Func {
                name: tokens::name(x.name),
                sized: self.sized_numbers(kinds, self.relaxed_params(f)),
                generics,
                params,
                ret,
                receiver,
                container,
                within: within(x.vis.module()),
                variadic: x.vari,

                is_promotable: x.konst && attribute("rustc_promotable").is_some(),
                is_unsafe: x.unsaf && !x.feat,
                has_features: x.feat,
                was_safe: x.unsaf && attribute("rustc_deprecated_safe_2024").is_some(),
                consts_as_args: attribute("rustc_legacy_const_generics").map_or(Box::default(), |(from, end)| {
                    let numbers = (from..end).map(|q| self.tok(q)).filter(|token| token.kind() == k::INT);
                    numbers.map(|token| token.payload()).collect()
                }),
                needs,
                unstable: if x.inl & crate::collect::NEWFN != 0 {
                    self.feature_of(attribute("unstable"))
                } else {
                    None
                },
            }
        })
    }
    fn adt(&self, id: ids::AdtId) -> &bi::Adt {
        let t = self.answers();
        let a = AdtId::at(id.0);
        // Not within the row: a length in a field may be computed by a body that names this very type.
        let is_written = self.adts[a].is_written() && self.adts[a].state == FieldsAre::Read;
        let written = if is_written {
            self.fields_of_type(a).map(|read| &read.1)
        } else {
            None
        };
        self.row_of_type(a, &t.body_adts, &t.unfinished.1, |x| {
            let own = a >= self.base.adts;
            let generics = self.listed_generics(Defaults::Adt(id)).clone();
            let needs = if x.is_written() {
                self.schemes(&self.head_of_type(a).clauses)
            } else {
                vec![]
            };
            let shape = |form: Form| match form {
                Form::Named | Form::Enum => bi::Shape::Named,
                Form::Tuple => bi::Shape::Tuple,
                Form::Unit => bi::Shape::Unit,
            };
            let fields = |first: FieldId, n: u32, is_enum: bool, is_tuple: bool| -> Vec<bi::Field> {
                let before = first.row() - x.f0.row();
                let l = self.fields.slice(first, n as usize).iter();
                l.enumerate()
                    .map(|(n, f)| bi::Field {
                        // Today's rows have no name for those of a tuple.
                        name: if is_tuple {
                            tokens::number(n as u32)
                        } else {
                            tokens::name(f.name)
                        },
                        ty: match written {
                            Some(types) => self.as_written(types[before + n]),
                            None => same(f.ty.term()),
                        },
                        within: within(f.vis.module()).filter(|_| !is_enum),
                    })
                    .collect()
            };
            let is_foreign = a < self.base.adts;
            let has_more = x.der & crate::attr::OPEN != 0;
            let variants: Vec<bi::Variant> = if x.is_enum() {
                (0..x.nvariants)
                    .map(|n| {
                        let id = x.variants.nth(n);
                        let v = &self.variants[id];
                        let shape = shape(v.kind);
                        bi::Variant {
                            name: tokens::name(v.name),
                            shape,
                            is_numbered: v.tok != 0,
                            is_open: is_foreign && v.open,
                            fields: fields(v.fields, v.nfields, true, shape == bi::Shape::Tuple),
                            constructor: (shape == bi::Shape::Tuple).then(|| numbers::of_variant(id)),
                        }
                    })
                    .collect()
            } else {
                let shape = shape(x.kind);
                vec![bi::Variant {
                    name: tokens::name(x.name),
                    shape,
                    is_numbered: false,
                    is_open: is_foreign && has_more,
                    fields: fields(x.fields, x.nfields, false, shape == bi::Shape::Tuple),
                    constructor: (shape == bi::Shape::Tuple).then(|| numbers::of_struct(a)),
                }]
            };
            // For sure, if one of its variants has only what is so by itself.
            let sure = |f: &bi::Field| match self.terms.kind(f.ty.erased) {
                Kind::Primitive(p) => p != Primitive::Never,
                Kind::Ref(_) | Kind::Pointer(_) | Kind::Slice | Kind::Dyn | Kind::FnPointer(..) => true,
                _ => f.ty.erased == self.terms.unit(),
            };
            let inhabited = variants.iter().any(|v| v.fields.iter().all(sure));
            bi::Adt {
                name: tokens::name(x.name),
                generics,
                is_enum: x.is_enum(),
                is_open: is_foreign && has_more && x.is_enum(),
                is_non_exhaustive: has_more && x.is_enum(),
                is_union: x.repr & crate::attr::UNION != 0,
                krate: numbers::crate_number(own),
                variants,
                needs,
                inhabited,
            }
        })
    }
    fn trait_(&self, id: ids::TraitId) -> &bi::Trait {
        let t = self.answers();
        t.body_traits.get(id.0, || {
            let tr = TraitId::at(id.0);
            let x = self.trait_ready(tr);
            let generics = self.listed_generics(Defaults::Trait(id)).clone();
            let own = self.terms.make(Kind::Trait(id), &self.declared_args(&generics.kinds));
            let (mut supers, mut supers_for) = (vec![], vec![]);
            for goal in Asker::new(self, Rules::Old, Mode::Check).supertraits(own) {
                let count = match self.terms.kind(goal) {
                    Kind::ForAll(count) => count,
                    _ => 0,
                };
                let mut terms = Terms::new(&self.terms);
                let inside = terms.inside_for(goal);
                let inside = terms.open(inside, &vec![self.terms.erased(); count as usize]);
                if let Kind::Trait(of) = self.terms.kind(inside) {
                    supers.push((of, inside));
                    if count != 0 {
                        supers_for.push((of, goal))
                    }
                }
            }
            bi::Trait {
                name: tokens::name(x.name),
                generics,
                fns: x
                    .f0
                    .run(x.nf)
                    .map(|f| (tokens::name(self.fns[f].name), ids::FnId(f.bits())))
                    .collect(),
                consts: x
                    .c0
                    .run(x.nc)
                    .map(|c| (tokens::name(self.consts[c].name), ids::ConstId(c.bits())))
                    .collect(),
                assocs: x
                    .t0
                    .run(x.nt)
                    .map(|i| (tokens::name(self.atys[i].name), ids::AssocId(i.bits())))
                    .collect(),
                supers,
                supers_for,
            }
        })
    }
    fn const_(&self, id: ids::ConstId) -> &bi::Const {
        let t = self.answers();
        if let Some(row) = t.consts.there(id.0) {
            return row;
        }
        let c = ConstId::at(id.0);
        // Before the row is begun: this may wait for the thread that evaluates constants, and that for the row.
        let ty = crate::ceval::type_of(self, c);
        t.consts.get(id.0, || {
            let x = &self.consts[c];
            let container = match x.home.get() {
                Home::Trait(tr) => bi::Container::Trait(ids::TraitId(tr.bits())),
                Home::Impl(i) => bi::Container::Impl(ids::ImplId(i.bits())),
                Home::Own if self_type(x.self_ty).is_some() => bi::Container::Impl(numbers::impl_of_const(c)),
                Home::Own => bi::Container::None,
            };
            let generics = match (x.home.as_trait(), x.imp.get()) {
                (Some(tr), _) => self.listed_generics(Defaults::Trait(ids::TraitId(tr.bits()))).clone(),
                (None, Some(id)) => self.generics_by(self.header_of_impl(id), x.module, None, &[x.igt]),
                (None, None) => bi::Generics::default(),
            };
            bi::Const {
                ty: same(ty.term()),
                generics,
                is_static: x.kind.is_static(),
                is_mut: x.kind == ConstKind::StaticMut,
                is_unsafe: x.unsaf,
                container,
                within: within(x.vis.peek()),
                // The row stands at the token behind the name.
                unstable: (c < self.base.consts && !matches!(container, bi::Container::None))
                    .then(|| crate::stability::item_attr(self, x.tok - 2, "unstable"))
                    .and_then(|attribute| self.feature_of(attribute)),
            }
        })
    }
    fn qualities(&self, id: ids::ConstId) -> Result<bi::Qualities, derust_body::problem::Missing> {
        let c = ConstId::at(id.0);
        crate::ceval::need(self, c);
        let has = self.consts[c].holds.peek();
        Ok(bi::Qualities { cell: has.has(Holds::CELL), drops: has.has(Holds::DROP) })
    }
    fn constant_term(&self, id: ids::ConstId) -> Option<Term> {
        let c = ConstId::at(id.0);
        let x = &self.consts[c];
        if x.is_generic() || x.kind.is_static() || !x.ty.peek().is_prim() || rows::puts_constant_off() {
            return None;
        }
        crate::ceval::need(self, c);
        Some((self.val(x.ty.peek(), x.number()?)).term())
    }
    fn value(&self, id: ids::ConstId, args: &[Term]) -> Option<bi::Value> {
        let args = crate::door::erased::Eraser::new(self).all(args, &mut |ty| ty).ok()?;
        if args.iter().any(|ty| self.hasp(*ty)) {
            return None;
        }
        Some(crate::ceval::as_pattern(self, ConstId::at(id.0), self.intern_tuple(&args)))
    }
    fn value_in(
        &self,
        from: bi::ScopeId,
        is: bi::Unnamed,
        in_body: bool,
        text: &mut derust_body::token::Text,
        ty: Term,
    ) -> Result<Term, derust_body::problem::Missing> {
        if rows::puts_constant_off() {
            return Err(derust_body::problem::Missing::ConstantOfType);
        }
        if self.ready.peek() == 0 {
            // It may call what an impl has.
            crate::decls::impls_early(self);
        }
        let ty = crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty);
        let ty = ty.map_err(|_| derust_body::problem::Missing::ConstantOfType)?;
        let scope = self.scope(from);
        // Parameters are not to be used in it.
        let is_plain = |n: &&(Space, Symbol, BodyDef)| match n.2 {
            BodyDef::Param(_) => is == bi::Unnamed::Repeat,
            BodyDef::ConstParam(_) => false,
            _ => true,
        };
        let scope = Scope {
            module: scope.module,
            blocks: scope.blocks.clone(),
            names: scope.names.iter().filter(is_plain).copied().collect(),
            own: scope.own,
            of_impl: scope.of_impl,
            env: scope.env.filter(|_| is == bi::Unnamed::Repeat),
            impls: vec![],
        };
        let module = scope.innermost();
        let t = self.answers();
        let last = scope
            .names
            .iter()
            .filter_map(|n| if let BodyDef::Param(n) = n.2 { Some(n + 1) } else { None })
            .max();
        let kinds: Box<[_]> = vec![ParamKind::Type; last.unwrap_or(0) as usize].into();
        let env = scope.env.unwrap_or_else(|| t.envs.add(&self.terms, vec![]));
        let generics = bi::Generics { kinds, ..Default::default() };
        let body = self.add_constant(0..0, ty, generics, env, scope);
        let value = crate::fail::guard(|| crate::ceval::value_of_text(self, module, body, text, ty));
        // Within a body what is behind may be wrong, too. In a declaration somebody else gathers.
        let is_in_body = in_body && self.ready.peek() == 3 && !crate::ceval::busy();
        value.map(Ty::term).map_err(|error| {
            if !is_in_body || error.why.is_internal() {
                error.raise();
            }
            self.note_in_body(error);
            derust_body::problem::Missing::WrongConstant
        })
    }
    fn object_lifetime(&self, of: Defaults, param: u32) -> Option<ObjectLifetime> {
        *self
            .answers()
            .object_lifetimes
            .get((of, param), || self.lifetime_by_bounds(of, param))
    }
    fn impl_trait(&self, from: bi::ScopeId, at: u32) -> Option<Term> {
        let impls = &self.scope(from).impls;
        impls.iter().find(|(token, _)| *token == at).map(|(_, is)| *is)
    }
    fn alias(&self, id: ids::AliasId) -> &bi::Alias {
        let table = &self.answers().aliases;
        if let Some(row) = table.there(id.0) {
            return row;
        }
        let read = || {
            let (header, ty) = self.read_alias(AliasId::at(id.0));
            let consts = bi::const_params(
                &self.terms,
                &header.clauses.iter().map(|c| self.as_written(*c)).collect::<Vec<_>>(),
            );
            let generics = bi::Generics { kinds: header.kinds.into(), outer: 0, unnamed: 0, consts };
            bi::Alias { ty: self.as_written(ty), generics }
        };
        // Outside of the row, which would wait for itself.
        let row = heads::while_reading_alias(self, AliasId::at(id.0), read);
        table.get(id.0, || row)
    }
    fn generics_of(&self, of: Defaults) -> &bi::Generics {
        self.listed_generics(of)
    }
    fn generics_of_assoc(&self, id: ids::AssocId, outer: usize) -> bi::Generics {
        self.generics_of_item(ATyId::at(id.0), outer)
    }
    fn trait_with(&self, id: ids::AssocId) -> Option<ids::TraitId> {
        self.atys[ATyId::at(id.0)]
            .of
            .peek()
            .as_trait()
            .map(|tr| ids::TraitId(tr.bits()))
    }
    fn names_opaque_types(&self) -> bool {
        ["type_alias_impl_trait", "impl_trait_in_assoc_type"].iter().any(|name| self.feature(name))
    }
    fn between_threads(&self, id: ids::TraitId) -> Option<derust_body::door::BetweenThreads> {
        use derust_body::door::BetweenThreads::{Sent, Shared};
        let row = &self.traits[TraitId::at(id.0)];
        match self.name(row.name) {
            "Send" if row.auto => Some(Sent),
            "Sync" if row.auto => Some(Shared),
            _ => None,
        }
    }
    fn is_auto_trait(&self, id: ids::TraitId) -> bool {
        self.traits[TraitId::at(id.0)].auto && !self.traits[TraitId::at(id.0)].is(La::FNPTR)
    }
    fn asked_of_object(&self, of: ids::TraitId) -> &[ids::AssocId] {
        &self.items_of_object(of).0
    }
    fn told_by_bounds(&self, of: ids::TraitId, item: ids::AssocId) -> Option<Term> {
        if self.trait_with(item) == Some(of) {
            return None;
        }
        self.items_of_object(of).1.iter().find(|told| told.0 == item).map(|told| told.1)
    }
    fn output_of_fn(&self, of: ids::TraitId) -> ids::AssocId {
        let lang = self.traits[TraitId::at(of.0)].lang.get();
        if matches!(lang, Some(La::ASYNC_FN | La::ASYNC_MUT | La::ASYNC_ONCE)) {
            // Behind the type of the future.
            let once = self.lang_trait(La::ASYNC_ONCE).expect("all three stand in core");
            return ids::AssocId(self.traits[once].t0.nth(1).bits());
        }
        // `A(u8) -> u8` for any trait names the item of that.
        let x = &self.traits[TraitId::at(of.0)];
        let own = x.t0.run(x.nt).find(|it| self.atys[*it].name == s::OUTPUT);
        ids::AssocId(own.unwrap_or(OUTPUT).bits())
    }
    fn own_assoc_named(&self, of: ids::TraitId, name: Symbol) -> Option<ids::AssocId> {
        let name = tokens::old(name)?;
        let x = &self.traits[TraitId::at(of.0)];
        let found = x.t0.run(x.nt).find(|it| self.atys[*it].name == name);
        found.map(|it| ids::AssocId(it.bits()))
    }
    fn assoc_named(&self, of: ids::TraitId, name: Symbol) -> Option<(ids::AssocId, Term)> {
        self.item_named(of, name)
    }
    fn said_of(&self, ty: Term, out: &mut Vec<Scheme>) {
        if let Kind::Assoc(id) = self.terms.kind(ty) {
            out.extend(self.said_of_item(ATyId::at(id.0)))
        }
    }
    fn inherent_impl(&self, id: ids::ImplId) -> &bi::Inherent {
        let t = self.answers();
        t.inherent_impls.get(id.0, || {
            let (igt, module, self_ty, own) = match numbers::impl_row(id) {
                ImplRow::OfFn(f) => {
                    let x = &self.fns[f];
                    (x.igt, x.module, x.self_ty, f >= self.base.fns)
                }
                ImplRow::OfConst(c) => {
                    let x = &self.consts[c];
                    (x.igt, x.module, x.self_ty, c >= self.base.consts)
                }
                ImplRow::OfTrait(_) | ImplRow::Derived(..) => {
                    unreachable!("an impl of a trait is asked of the solver's rows")
                }
            };
            let written = match numbers::impl_row(id) {
                ImplRow::OfFn(f) => self.fns[f].imp.get(),
                ImplRow::OfConst(c) => self.consts[c].imp.get(),
                _ => None,
            };
            let header = self.header_of_impl(written.expect("only a text has such an impl"));
            let generics = self.generics_by(header, module, None, &[igt]);
            let needs = self.schemes(&header.clauses);
            bi::Inherent {
                self_ty: same(self_ty.term()),
                outlives: vec![],
                needs,
                krate: numbers::crate_number(own),
                generics,
            }
        })
    }
    fn default_of(&self, item: Defaults, param: u32) -> Option<Scheme> {
        *self.answers().defaults.get((item, param), || {
            let kinds = &self.listed_generics(item).kinds;
            if kinds.get(param as usize) == Some(&ParamKind::Lifetime) {
                return None;
            }
            let kept: Option<Vec<(u32, Term)>> = self.kept(self.record_of(item), kept::part::DEFAULTS);
            let default = match kept {
                Some(all) => all.into_iter().find(|default| default.0 == param).map(|default| default.1),
                None => {
                    let _entered = heads::enter(heads::Part::Default(item, param))
                        .unwrap_or_else(|| self.default_is_itself(item, param));
                    declared::read_or_fail(declared::Reader::new(self).default_of(item, param))
                }
            };
            default.map(|ty| self.as_written(ty))
        })
    }
    fn said(&self, id: ids::FnId) -> Option<bi::Said<'_>> {
        match self.fn_row(id) {
            FnRow::Fn(f) => self.all_said(f),
            FnRow::Constructor(..) => None,
        }
    }
    fn captured_by(&self, id: ids::OpaqueId) -> (usize, usize) {
        G::captured_by(self, id)
    }
    fn said_of_body(&self, id: bi::BodyId) -> Option<bi::Said<'_>> {
        match numbers::body_row(id) {
            numbers::BodyRow::Fn(f) => {
                let entered = self.entered(id);
                let said = entered
                    .said
                    .get_or_make(|| self.said_in_body(f))
                    .as_ref()?;
                let SaidOfBody { kinds, clauses, me, of, pointer, late, gives, env } = said;
                let (me, of, pointer, gives, env) = (*me, *of, *pointer, *gives, Some(*env));
                Some(bi::Said { kinds, clauses, me, of, pointer, late, gives, env })
            }
            numbers::BodyRow::Constant(_) => None,
        }
    }
    fn may_dangle(&self, id: ids::ImplId) -> Vec<u32> {
        let ImplRow::OfTrait(i) = numbers::impl_row(id) else {
            return vec![];
        };
        let im = &self.timpls[i];
        let Some(name) = self.syms.find("may_dangle") else {
            return vec![];
        };
        let tok = crate::lex::tok(crate::lex::k::IDENT, name);
        let params: Vec<u32> = crate::implementers::starts_of_params(self, im.tok)
            .into_iter()
            .zip(0..)
            .filter(|(at, _)| self.tok(*at) == crate::lex::k::HASH && self.tok(*at + 2) == tok)
            .map(|(_, n)| n)
            .collect();
        let terms = derust_traits::items::Items::terms(self);
        let head = derust_traits::items::Items::impl_(self, id).head.written;
        let me = terms.children(terms.children(head)[0]);
        let is_one = |arg: &Term| match terms.kind(*arg) {
            Kind::Param(n) | Kind::Named(n) => params.contains(&n),
            _ => false,
        };
        (0..).zip(me).filter(|(_, arg)| is_one(arg)).map(|(n, _)| n).collect()
    }
    fn auto_trait_order(&self, id: ids::TraitId) -> u128 {
        id.0 as u128
    }

    fn may_call_drop(&self, body: bi::BodyId) -> bool {
        self.in_lib(self.scope(Door::body(self, body).scope).module)
    }
    fn wants_no_autoref(&self, id: ids::FnId) -> bool {
        let numbers::FnRow::Fn(f) = self.fn_row(id) else { return false };
        f < self.base.fns && crate::stability::fn_attr(self, f, "rustc_no_implicit_autorefs").is_some()
    }
    fn is_structural(&self, id: ids::AdtId) -> bool {
        let a = AdtId::at(id.0);
        // Those of the library are, but for what can't stand in a constant.
        if a < self.base.adts {
            return true;
        }
        // What this compiler derives has no impl of the mark.
        let bit = crate::builtin::DERIVES.iter().position(|(_, lang)| *lang == La::EQ);
        if bit.is_some_and(|bit| self.adts[a].der >> bit & 1 != 0) {
            return true;
        }
        let mark = self.lang_trait(La::STRUCTEQ);
        mark.is_none_or(|tr| {
            !self.is_refused(&self.within_type(a), self.bound_on(tr, self.own_type(a)))
        })
    }
    fn lacks_features_of(&self, body: bi::BodyId, id: ids::FnId) -> bool {
        let FnRow::Fn(callee) = self.fn_row(id) else {
            return false;
        };
        let caller = match body_row(body) {
            BodyRow::Fn(f) => Some(f),
            BodyRow::Constant(_) => None,
        };
        *self.answers().lacks_features.get((caller, callee), || !self.has_all_features_of(caller, callee))
    }
    fn body(&self, id: bi::BodyId) -> &bi::Body {
        &self.entered(id).body
    }
    fn closure_at(&self, _: bi::BodyId, _: u32) -> Option<derust_body::types::ClosureItem> {
        // Each reading gives it another one: tokens that macros make take the place of others, and a body may be read
        // twice.
        Some(derust_body::types::ClosureItem(self.answers().closures.fetch_add(1, Relaxed)))
    }
    fn new_coroutine(&self, of: derust_traits::items::Coroutine) -> ids::CoroutineId {
        let answers = self.answers();
        let id = ids::CoroutineId(answers.closures.fetch_add(1, Relaxed));
        answers.coroutines.get(id.0, || of);
        id
    }
    fn text(&self, of: Symbol) -> &str {
        self.text_for_body(of)
    }
    fn literal(&self, of: Symbol) -> Option<LiteralRead<'_>> {
        self.literal_for_body(of)
    }
    fn symbol(&self, text: &str) -> Option<Symbol> {
        self.syms.find(text).map(tokens::name)
    }
    fn lang(&self) -> &bi::Lang {
        &self.answers().body_lang
    }
    fn reaches(&self, from: bi::ScopeId, module: ModuleId) -> bool {
        let scope = self.scope(from);
        let vis = ModId::at(module.0);
        // What the compiler adds to core and alloc looks into types whose fields only their own module sees.
        let is_added = || {
            self.in_lib(scope.module)
                && matches!(self.name(self.modules[scope.module].name), "intrinsics_" | "boxes_")
                && self.crate_of(vis) == self.crate_of(scope.module)
        };
        self.sees(vis, scope.module) || is_added() || scope.blocks.iter().any(|block| self.sees(vis, *block))
    }
    fn krate(&self) -> ids::CrateId {
        ids::CrateId(1)
    }
    fn sees(&self) -> &ids::Crates {
        &self.answers().sees
    }
    fn sees_from(&self, body: bi::BodyId) -> &ids::Crates {
        let (t, root) = (self.answers(), self.crate_of(self.entered(body).scope.module));
        if root == self.root.peek() {
            return &t.sees;
        }
        let Some(first) = self.crates.iter().position(|krate| krate.root == root) else {
            return &t.sees;
        };
        t.others_see[first].get_or_init(|| {
            let mut all = vec![first];
            let mut next = 0;
            while let Some(n) = all.get(next).copied() {
                next += 1;
                for (_, id) in &self.crates[n].externs {
                    let of = self.crates.iter().position(|krate| krate.id == *id);
                    all.extend(of.filter(|of| !all.contains(of)));
                }
            }
            let own = all.into_iter().map(numbers::other_crate);
            [numbers::LIBRARY].into_iter().chain(own).collect()
        })
    }
    fn edition(&self) -> u32 {
        self.answers().edition
    }
    fn edition_at(&self, at: u32) -> u32 {
        self.edition_of(at).parse().unwrap_or(2021)
    }
    fn has_feature(&self, of: bi::ScopeId, name: Symbol) -> bool {
        let name = self.text_for_body(name);
        let root = self.crate_of(self.scope(of).module);
        if root == self.root.peek() {
            return self.syms.find(name).is_some_and(|name| self.answers().features.contains(&name));
        }
        let of_crate = self.crates.iter().find(|krate| krate.root == root);
        of_crate.is_some_and(|krate| krate.named.lines().any(|known| known == name))
    }
    fn is_of_this_crate(&self, of: bi::ScopeId) -> bool {
        self.crate_of(self.scope(of).module) == self.root.peek()
    }
    fn is_own(&self, of: bi::ScopeId, item: ids::Item) -> bool {
        let module = match item {
            ids::Item::Function(id) => match self.fn_row(id) {
                FnRow::Fn(f) => self.fns[f].module,
                FnRow::Constructor(a, _) => self.adts[a].module,
            },
            ids::Item::Const(id) => self.consts[ConstId::at(id.0)].module,
            _ => return self.crate_of(self.scope(of).module) == self.root.peek(),
        };
        self.crate_of(module) == self.crate_of(self.scope(of).module)
    }
}
/// Of an item with this visibility: nothing, if all see it.
fn within(vis: ModId) -> Option<ModuleId> {
    (vis != ModId::TOP).then(|| ModuleId(vis.bits()))
}
