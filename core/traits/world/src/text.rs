//! Small worlds written as text, for tests that need no data of rustc:
//!
//! ```text
//! trait Iterator { type Item; }   auto trait Send;   trait Copy: Clone;
//! struct Vec<T>(*mut T);          enum-like types are structs too
//! impl<T: Clone> Clone for Vec<T>;
//! impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; }
//! opaque Hidden: Clone + Send = Vec<u8>;    a type behind which the last one is
//! ```
//!  Traits with names that the compiler knows are those: `Sized`, `Clone`, `Fn` .. Every type parameter is `Sized` but
//! for `T: ?Sized`. Mistakes in the text are panics.
use crate::{read::lang_trait, ImplRow, ItemInfo, ItemNumber, World};
use derust_traits::{
    env::Envs, heads::Head, ids::*, items::*, known::Rules, known::Verdict, solve::*, term::*, terms::Terms,
};
use rustc_hash::FxHashMap;

pub struct TextWorld {
    pub world: World,
    names: FxHashMap<String, Item>,
}

/// The parameters of an item, by name.
#[derive(Clone, Default)]
struct Scope {
    params: Vec<(String, ParamKind)>,
    /// Those of `for<..>`, the innermost last.
    binders: Vec<Vec<String>>,
}

struct Parser<'a, 'w> {
    tokens: Vec<String>,
    at: usize,
    names: &'a FxHashMap<String, Item>,
    scope: Scope,
    terms: &'a mut Terms<'w>,
    variables: &'a FxHashMap<String, Term>,
}

fn tokens(text: &str) -> Vec<String> {
    let mut all = vec![];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        let mut token = c.to_string();
        let is_word = c.is_alphanumeric() || c == '_';
        // A lifetime, or a variable of the question.
        if is_word || c == '\'' || c == '?' {
            while let Some(next) = chars.next_if(|n| n.is_alphanumeric() || *n == '_') {
                token.push(next);
            }
        } else if let Some(next) = chars.next_if(|&n| matches!((c, n), (':', ':') | ('-', '>') | ('=', '='))) {
            token.push(next);
        }
        all.push(token);
    }
    all
}

impl Parser<'_, '_> {
    fn peek(&self) -> &str {
        self.tokens.get(self.at).map_or("", |t| t)
    }
    fn next(&mut self) -> String {
        self.at += 1;
        self.tokens[self.at - 1].clone()
    }
    fn eat(&mut self, token: &str) -> bool {
        let is_there = self.peek() == token;
        self.at += usize::from(is_there);
        is_there
    }
    fn expect(&mut self, token: &str) {
        assert!(self.eat(token), "`{token}` is wanted before `{}`", self.tokens[self.at..].join(" "));
    }
    /// What stands before `end`, with commas between; `end` is read as well.
    fn list<X>(&mut self, end: &str, mut one: impl FnMut(&mut Self) -> X) -> Vec<X> {
        let mut all = vec![];
        while !self.eat(end) {
            all.push(one(self));
            if self.peek() != end {
                self.expect(",");
            }
        }
        all
    }
    fn make(&mut self, kind: Kind, children: &[Term]) -> Term {
        self.terms.make(kind, children)
    }

    fn lifetime(&mut self, name: &str) -> Term {
        let kind = if name == "'static" {
            Kind::Static
        } else if name == "'_" {
            Kind::Erased
        } else if let Some(bound) = self.bound(name) {
            bound
        } else {
            Kind::Named(self.param(name).unwrap_or_else(|| panic!("the lifetime {name}")))
        };
        self.make(kind, &[])
    }
    fn bound(&self, name: &str) -> Option<Kind> {
        let mut outwards = self.scope.binders.iter().rev().enumerate();
        outwards
            .find_map(|(depth, names)| Some(Kind::Bound(depth as u16, names.iter().position(|n| n == name)? as u16)))
    }
    fn param(&self, name: &str) -> Option<u32> {
        self.scope.params.iter().position(|(n, _)| n == name).map(|i| i as u32)
    }
    /// `for<'a, 'b>`, if it is there, around what `inside` reads.
    fn binder<X>(&mut self, inside: impl FnOnce(&mut Self) -> X) -> (u16, X) {
        let mut names = vec![];
        if self.eat("for") {
            self.expect("<");
            names = self.list(">", Self::next);
        }
        if names.is_empty() {
            return (0, inside(self));
        }
        let n = names.len() as u16;
        self.scope.binders.push(names);
        let inner = inside(self);
        self.scope.binders.pop();
        (n, inner)
    }

    fn arguments(&mut self) -> Vec<Term> {
        if self.eat("<") {
            self.list(">", Self::ty)
        } else {
            vec![]
        }
    }
    /// A type, or a lifetime as an argument.
    fn ty(&mut self) -> Term {
        if self.peek().starts_with('\'') {
            let name = self.next();
            return self.lifetime(&name);
        }
        if ["for", "fn"].contains(&self.peek()) {
            let (lifetimes, types) = self.binder(|p| {
                p.expect("fn");
                p.expect("(");
                let mut types = p.list(")", Self::ty);
                let unit = p.make(Kind::Tuple, &[]);
                types.push(if p.eat("->") { p.ty() } else { unit });
                types
            });
            let abi = self.terms.global.text("Rust");
            return self.make(Kind::FnPointer(FnHeader { abi, safe: true, variadic: false }, lifetimes), &types);
        }
        let mutability = |p: &mut Self| if p.eat("mut") { Mutability::Mut } else { Mutability::Not };
        let first = self.next();
        match first.as_str() {
            "&" => {
                let name = if self.peek().starts_with('\'') {
                    self.next()
                } else {
                    "'_".into()
                };
                let lifetime = self.lifetime(&name);
                let mutability = mutability(self);
                let of = self.ty();
                self.make(Kind::Ref(mutability), &[lifetime, of])
            }
            "*" => {
                let mutability = mutability(self);
                self.eat("const");
                let of = self.ty();
                self.make(Kind::Pointer(mutability), &[of])
            }
            "(" => {
                let types = self.list(")", Self::ty);
                self.make(Kind::Tuple, &types)
            }
            "[" => {
                let of = self.ty();
                self.expect("]");
                self.make(Kind::Slice, &[of])
            }
            "<" => self.assoc_type(),
            "dyn" => {
                let mut parts = vec![self.lifetime("'_")];
                loop {
                    parts.push(self.dyn_part());
                    if !self.eat("+") {
                        break;
                    }
                }
                self.make(Kind::Dyn, &parts)
            }
            name if name.starts_with('?') => self.variables[name],
            name => {
                if let Some(primitive) = Primitive::ALL.into_iter().find(|p| p.name() == name) {
                    return self.terms.global.primitive(primitive);
                }
                if let Some(i) = self.param(name) {
                    return self.make(Kind::Param(i), &[]);
                }
                if let Some(&Item::Opaque(id)) = self.names.get(name) {
                    return self.make(Kind::Opaque(id), &[]);
                }
                let Some(&Item::Adt(id)) = self.names.get(name) else {
                    panic!("no type {name}")
                };
                let arguments = self.arguments();
                self.make(Kind::Adt(id), &arguments)
            }
        }
    }
    fn trait_name(&mut self) -> TraitId {
        let name = self.next();
        let Some(&Item::Trait(id)) = self.names.get(&name) else {
            panic!("no trait {name}")
        };
        id
    }
    fn dyn_part(&mut self) -> Term {
        let is_auto = |p: &Self| p.names.contains_key(&format!("auto {}", p.peek()));
        if is_auto(self) {
            let id = self.trait_name();
            return self.make(Kind::DynAuto(id), &[]);
        }
        let (lifetimes, (id, arguments)) = self.binder(|p| (p.trait_name(), p.arguments()));
        self.make(Kind::DynTrait(id, lifetimes), &arguments)
    }
    /// What follows the `<` of `<A as Trait<..>>::Name`.
    fn assoc_type(&mut self) -> Term {
        let mut arguments = vec![self.ty()];
        self.expect("as");
        let of = self.next();
        arguments.extend(self.arguments());
        self.expect(">");
        self.expect("::");
        let name = format!("{of}::{}", self.next());
        let Some(&Item::Assoc(id)) = self.names.get(&name) else {
            panic!("no associated type {name}")
        };
        self.make(Kind::Assoc(id), &arguments)
    }

    /// The bounds behind `of:`, with `+` between, as goals. Says whether `?Sized` is among them.
    fn bounds(&mut self, of: Term, goals: &mut Vec<Term>) -> bool {
        let mut may_be_unsized = false;
        loop {
            if self.eat("?Sized") {
                may_be_unsized = true;
            } else if self.peek().starts_with('\'') {
                let lifetime = self.ty();
                let is_lifetime = self.terms.kind(of).is_lifetime();
                goals.push(self.make(
                    if is_lifetime {
                        Kind::Outlives
                    } else {
                        Kind::TypeOutlives
                    },
                    &[of, lifetime],
                ));
            } else {
                let (lifetimes, goal) = self.binder(|p| {
                    let is_negative = p.eat("!");
                    let id = p.trait_name();
                    let mut arguments = vec![of];
                    arguments.extend(p.arguments());
                    p.make(
                        if is_negative {
                            Kind::NotTrait(id)
                        } else {
                            Kind::Trait(id)
                        },
                        &arguments,
                    )
                });
                goals.push(self.for_all(lifetimes, goal));
            }
            if !self.eat("+") {
                return may_be_unsized;
            }
        }
    }
    fn for_all(&mut self, lifetimes: u16, goal: Term) -> Term {
        if lifetimes == 0 {
            goal
        } else {
            self.make(Kind::ForAll(lifetimes), &[goal])
        }
    }
    /// `A: Trait<..>`, `A == B`, `wf A`, or one of them behind `for<..>`.
    fn goals(&mut self, goals: &mut Vec<Term>) {
        if self.eat("wf") {
            let of = self.ty();
            goals.push(self.make(Kind::WellFormed, &[of]));
            return;
        }
        let is_for_goal = self.peek() == "for" && {
            let end = self.tokens[self.at..].iter().position(|t| t == ">").expect("the end of `for<`");
            self.tokens[self.at + end + 1] != "fn"
        };
        if !is_for_goal {
            let of = self.ty();
            return self.goals_about(of, goals);
        }
        let (lifetimes, inner) = self.binder(|p| {
            let mut inner = vec![];
            let of = p.ty();
            p.goals_about(of, &mut inner);
            inner
        });
        for goal in inner {
            goals.push(self.for_all(lifetimes, goal));
        }
    }
    fn goals_about(&mut self, of: Term, goals: &mut Vec<Term>) {
        if self.eat("==") {
            let value = self.ty();
            goals.push(self.make(Kind::Equal, &[of, value]));
        } else {
            self.expect(":");
            self.bounds(of, goals);
        }
    }

    /// `<'a, T: Clone>`: the parameters go into the scope, what is said of them into `goals`.
    fn params(&mut self, sized: Option<TraitId>, goals: &mut Vec<Term>) {
        if !self.eat("<") {
            return;
        }
        // Bounds may name parameters that come later.
        let mut depth = 1;
        for i in self.at.. {
            match self.tokens[i].as_str() {
                "<" => depth += 1,
                ">" => depth -= 1,
                name if depth == 1 && ["<", ","].contains(&self.tokens[i - 1].as_str()) => {
                    let kind = if name.starts_with('\'') {
                        ParamKind::Lifetime
                    } else {
                        ParamKind::Type
                    };
                    self.scope.params.push((name.into(), kind));
                }
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        self.list(">", |p| {
            let is_type = !p.peek().starts_with('\'');
            let param = p.ty();
            let may_be_unsized = p.eat(":") && p.bounds(param, goals);
            if let Some(sized) = sized.filter(|_| is_type && !may_be_unsized) {
                goals.push(p.make(Kind::Trait(sized), &[param]));
            }
        });
    }
    fn conditions(&mut self, goals: &mut Vec<Term>) {
        if self.eat("where") {
            loop {
                self.goals(goals);
                if !self.eat(",") {
                    break;
                }
            }
        }
    }
}

impl TextWorld {
    pub fn new(text: &str) -> TextWorld {
        let mut this = TextWorld { world: World::new(), names: FxHashMap::default() };
        let tokens = tokens(text);
        this.enter_names(&tokens);
        this.world.envs = Envs::new(&this.world.terms, this.world.lang.sized);
        let mut at = 0;
        while at < tokens.len() {
            at = this.item(&tokens, at);
        }
        this.world.work_out_variances();
        this
    }
    /// Numbers all items, so that they may name each other in any order.
    fn enter_names(&mut self, tokens: &[String]) {
        let mut inside = String::new();
        for (i, token) in tokens.iter().enumerate() {
            let Some(name) = tokens.get(i + 1) else { break };
            let (item, path) = match token.as_str() {
                "trait" => {
                    inside = name.clone();
                    (Item::Trait(TraitId(self.number())), name.clone())
                }
                "struct" => (Item::Adt(AdtId(self.number())), name.clone()),
                "opaque" => (Item::Opaque(OpaqueId(self.number())), name.clone()),
                "impl" => {
                    inside.clear();
                    continue;
                }
                "type" if !inside.is_empty() => (Item::Assoc(AssocId(self.number())), format!("{inside}::{name}")),
                _ => continue,
            };
            self.world
                .items
                .push(ItemInfo { hash: 0, path: path.as_str().into(), krate: CrateId(0) });
            if let Item::Trait(id) = item {
                match lang_trait(name) {
                    Some(LangTrait::Sized) => self.world.lang.sized = Some(id),
                    Some(LangTrait::Copy) => self.world.lang.copy = Some(id),
                    Some(LangTrait::Future) => self.world.lang.future = Some(id),
                    _ => {}
                }
                if i > 0 && tokens[i - 1] == "auto" {
                    self.names.insert(format!("auto {name}"), item);
                }
            }
            self.names.insert(path, item);
        }
    }
    fn number(&self) -> u32 {
        self.world.items.len() as u32
    }

    /// Reads one item and says where the next begins.
    fn item(&mut self, tokens: &[String], at: usize) -> usize {
        let terms = std::mem::take(&mut self.world.terms);
        let sized = self.world.lang.sized;
        let mut its_terms = Terms::new(&terms);
        let no_variables = FxHashMap::default();
        let mut p = Parser {
            tokens: tokens.to_vec(),
            at,
            names: &self.names,
            scope: Scope::default(),
            terms: &mut its_terms,
            variables: &no_variables,
        };
        let is_auto = p.eat("auto");
        let read = match p.next().as_str() {
            "trait" => Read::Trait(p.trait_item(is_auto, sized)),
            "struct" => Read::Adt(p.struct_item(sized)),
            "impl" => Read::Impl(p.impl_item(sized)),
            "opaque" => Read::Opaque(p.opaque_item(sized)),
            other => panic!("{other} begins no item"),
        };
        let end = p.at;
        self.world.terms = terms;
        match read {
            Read::Trait((id, row, assocs)) => {
                self.world.traits.insert(id, row);
                assocs.into_iter().for_each(|(id, row)| self.world.assocs.insert(id, row));
            }
            Read::Adt((id, row)) => self.world.adts.insert(id, row),
            Read::Impl(row) => self.enter_impl(row),
            Read::Opaque((id, row)) => self.world.opaques.insert(id, row),
        }
        end
    }
    fn enter_impl(&mut self, row: Impl) {
        let world = &mut self.world;
        let id = ImplId(world.impls.len() as u32);
        let item = ItemNumber(world.items.len() as u32);
        world
            .items
            .push(ItemInfo { hash: 0, path: format!("impl {}", id.0).into(), krate: row.krate });
        world.impl_ids.insert(item, id);
        let terms = Terms::new(&world.terms);
        let bucket = match Head::of(&terms, terms.child(row.head.erased, 0)) {
            Some(head) => world.by_head.entry((row.of, head)).or_default(),
            None => world.blanket.get_or_insert_with(row.of, Default::default),
        };
        bucket.add(&terms, row.head.erased, id);
        world.impls.push(ImplRow { item, row: Some(row) });
    }

    pub fn named(&self, name: &str) -> Item {
        self.names[name]
    }

    // ---- questions

    /// The bounds of an item with these parameters, `<T: Clone> where Vec<T>: Send`.
    pub fn env(&self, text: &str) -> EnvId {
        let (goals, _) = self.read(&mut Terms::new(self.world.terms()), "", text, &FxHashMap::default());
        self.world
            .envs()
            .add(self.world.terms(), goals.into_iter().map(|t| scheme(self.world.terms(), t)).collect())
    }
    /// One goal that names these parameters, `<T, U>`, by their numbers.
    pub fn goal_with(&self, params: &str, goal: &str) -> Term {
        let mut terms = Terms::new(self.world.terms());
        let goals = self.read(&mut terms, goal, params, &FxHashMap::default()).1;
        goals[0]
    }
    /// The bounds of a type's declaration are in scope within it.
    pub fn set_bounds(&mut self, name: &str) {
        let Item::Adt(id) = self.named(name) else {
            panic!("{name} is no type")
        };
        let clauses = self.world.adt(id).expect("a type of this world").clauses.clone();
        let env = self.world.envs.add(&self.world.terms, clauses);
        self.world.item_envs.insert(ItemNumber(id.0), env);
    }
    /// The goals of `params`, and those of `goals`, which may name its parameters.
    fn read(
        &self,
        terms: &mut Terms,
        goals: &str,
        params: &str,
        variables: &FxHashMap<String, Term>,
    ) -> (Vec<Term>, Vec<Term>) {
        let mut p = Parser {
            tokens: tokens(params),
            at: 0,
            names: &self.names,
            scope: Scope::default(),
            terms,
            variables,
        };
        let mut given = vec![];
        p.params(self.world.lang.sized, &mut given);
        p.conditions(&mut given);
        (p.tokens, p.at) = (tokens(goals), 0);
        let mut wanted = vec![];
        while p.at < p.tokens.len() {
            p.goals(&mut wanted);
            p.eat(",");
        }
        given.iter().chain(&wanted).for_each(|&goal| self.check_arguments(terms, goal));
        (given, wanted)
    }
    /// A type with too few arguments is a mistake of the test.
    fn check_arguments(&self, terms: &Terms, goal: Term) {
        terms.visit(goal, &mut |t| {
            if let Kind::Adt(id) = terms.kind(t) {
                let wanted = self.world.adt(id).expect("a type of this world").params.len();
                assert_eq!(terms.children(t).len(), wanted, "arguments of {}", self.world.show(terms, t));
            }
            true
        });
    }
    pub fn body(&self, params: &str) -> TextBody<'_> {
        let asker = Asker::new(&self.world, Rules::Old, derust_traits::known::Mode::Check);
        TextBody {
            of: self,
            params: params.into(),
            env: self.env(params),
            asker,
            variables: FxHashMap::default(),
        }
    }
    /// Whether these goals hold in an item with these parameters.
    pub fn verdict(&self, params: &str, goals: &str) -> Verdict {
        let mut body = self.body(params);
        let goals = body.goals(goals);
        let env = body.env;
        body.asker
            .try_all(goals.into_iter().map(|goal| Pending::new(goal, env)).collect())
            .verdict
    }
}

enum Read {
    Trait((TraitId, Trait, Vec<(AssocId, Assoc)>)),
    Adt((AdtId, Adt)),
    Impl(Impl),
    Opaque((OpaqueId, Opaque)),
}

fn scheme(terms: &Global, written: Term) -> Scheme {
    Scheme { erased: Terms::new(terms).erase(written), written }
}

impl Parser<'_, '_> {
    fn schemes(&self, all: Vec<Term>) -> Vec<Scheme> {
        all.into_iter().map(|t| scheme(self.terms.global, t)).collect()
    }
    fn kinds(&self) -> Box<[ParamKind]> {
        self.scope.params.iter().map(|(_, kind)| *kind).collect()
    }
    fn trait_item(&mut self, is_auto: bool, sized: Option<TraitId>) -> (TraitId, Trait, Vec<(AssocId, Assoc)>) {
        let trait_name = self.peek().to_string();
        let id = self.trait_name();
        self.scope.params.push(("Self".into(), ParamKind::Type));
        let (mut supers, mut others) = (vec![], vec![]);
        self.params(sized, &mut others);
        let me = self.make(Kind::Param(0), &[]);
        if self.eat(":") {
            self.bounds(me, &mut supers);
        }
        let mut assocs = vec![];
        if self.eat("{") {
            while !self.eat("}") {
                self.expect("type");
                let Some(&Item::Assoc(assoc)) = self.names.get(&format!("{trait_name}::{}", self.next())) else {
                    unreachable!("it was entered")
                };
                let arguments: Vec<Term> = (0..self.scope.params.len() as u32)
                    .map(|i| self.make(Kind::Param(i), &[]))
                    .collect();
                let itself = self.make(Kind::Assoc(assoc), &arguments);
                let mut bounds = vec![];
                let may_be_unsized = self.eat(":") && self.bounds(itself, &mut bounds);
                if let Some(sized) = sized.filter(|_| !may_be_unsized) {
                    bounds.push(self.make(Kind::Trait(sized), &[itself]));
                }
                self.expect(";");
                let row = Assoc {
                    of: id,
                    lang: (trait_name == "FnOnce").then_some(LangAssoc::FnOnceOutput),
                    is_type: true,
                    params: self.kinds(),
                    bounds: self.schemes(bounds),
                    inner_bounds: vec![],
                    clauses: vec![],
                };
                assocs.push((assoc, row));
            }
        } else {
            self.expect(";");
        }
        let lang = lang_trait(&trait_name);
        let supers = self.schemes(supers);
        let row = Trait {
            is_auto,
            is_coinductive: is_auto || lang == Some(LangTrait::Sized),
            is_marker: false,
            is_implicit: lang == Some(LangTrait::Sized),
            is_fundamental: matches!(lang, Some(LangTrait::Sized | LangTrait::Fn(_))),
            is_dyn_compatible: !matches!(lang, Some(LangTrait::Sized | LangTrait::Clone | LangTrait::Copy)),
            is_alias: false,
            lang,
            params: self.kinds(),
            clauses: supers.iter().copied().chain(self.schemes(others)).collect(),
            supers,
            items: assocs.iter().map(|(id, _)| *id).collect(),
        };
        (id, row, assocs)
    }
    fn struct_item(&mut self, sized: Option<TraitId>) -> (AdtId, Adt) {
        let name = self.next();
        let Some(&Item::Adt(id)) = self.names.get(&name) else {
            unreachable!("it was entered")
        };
        let mut clauses = vec![];
        self.params(sized, &mut clauses);
        self.conditions(&mut clauses);
        self.expect("(");
        let fields = self.list(")", Self::ty);
        self.expect(";");
        let fields = self.schemes(fields);
        let row = Adt {
            is_struct: true,
            is_phantom: name == "PhantomData",
            is_manually_drop: false,
            has_unsafe_fields: false,
            is_fundamental: name == "Box",
            params: self.kinds(),
            variances: Box::new([]),
            sized: fields.last().copied(),
            meta_sized: None,
            discriminant: None,
            last: fields.last().copied(),
            fields,
            clauses: self.schemes(clauses),
        };
        (id, row)
    }
    fn opaque_item(&mut self, sized: Option<TraitId>) -> (OpaqueId, Opaque) {
        let name = self.next();
        let Some(&Item::Opaque(id)) = self.names.get(&name) else {
            unreachable!("it was entered")
        };
        let itself = self.make(Kind::Opaque(id), &[]);
        let mut bounds = vec![];
        if self.eat(":") {
            self.bounds(itself, &mut bounds);
        }
        if let Some(sized) = sized {
            bounds.push(self.make(Kind::Trait(sized), &[itself]));
        }
        self.expect("=");
        let hidden = self.ty();
        self.expect(";");
        let hidden = Some(scheme(self.terms.global, hidden));
        (id, Opaque { hidden, bounds: self.schemes(bounds), inner_bounds: vec![], clauses: vec![] })
    }
    fn impl_item(&mut self, sized: Option<TraitId>) -> Impl {
        let mut clauses = vec![];
        self.params(sized, &mut clauses);
        let is_negative = self.eat("!");
        let of = self.trait_name();
        let trait_name = self.tokens[self.at - 1].clone();
        let others = self.arguments();
        self.expect("for");
        let mut arguments = vec![self.ty()];
        arguments.extend(others);
        let head = self.make(
            if is_negative {
                Kind::NotTrait(of)
            } else {
                Kind::Trait(of)
            },
            &arguments,
        );
        self.conditions(&mut clauses);
        let mut values = FxHashMap::default();
        if self.eat("{") {
            while !self.eat("}") {
                self.expect("type");
                let name = format!("{trait_name}::{}", self.next());
                let Some(&Item::Assoc(assoc)) = self.names.get(&name) else {
                    panic!("no associated type {name}")
                };
                self.expect("=");
                let value = self.ty();
                self.expect(";");
                let value = Some(scheme(self.terms.global, value));
                values.insert(assoc, AssocValue { value, is_final: true, is_own: true });
            }
        } else {
            self.expect(";");
        }
        Impl {
            krate: CrateId(0),
            of,
            is_negative,
            is_default: false,
            is_for_unsized: false,
            params: self.kinds(),
            head: scheme(self.terms.global, head),
            clauses: self.schemes(clauses),
            wider: vec![],
            values,
        }
    }
}

/// Somebody who asks within one item. `?x` is a variable, the same one each time.
pub struct TextBody<'w> {
    pub of: &'w TextWorld,
    params: String,
    pub env: EnvId,
    pub asker: Asker<'w, World>,
    variables: FxHashMap<String, Term>,
}

impl TextBody<'_> {
    /// After `Asker::next_body`: the names stand for new variables.
    pub fn forget_variables(&mut self) {
        self.variables.clear();
    }
    fn enter_variables(&mut self, text: &str) {
        for name in tokens(text).into_iter().filter(|t| t.starts_with('?') && t != "?Sized") {
            let kind = if name.starts_with("?int") {
                VarKind::Integer
            } else {
                VarKind::Type
            };
            let asker = &mut self.asker;
            self.variables.entry(name).or_insert_with(|| asker.variable(kind));
        }
    }
    pub fn goals(&mut self, text: &str) -> Vec<Term> {
        self.enter_variables(text);
        let goals = self.of.read(&mut self.asker.terms, text, &self.params, &self.variables).1;
        goals.into_iter().map(|goal| self.asker.terms.erase(goal)).collect()
    }
    pub fn goal(&mut self, text: &str) -> Term {
        let goals = self.goals(text);
        assert_eq!(goals.len(), 1, "{text}");
        goals[0]
    }
    pub fn ty(&mut self, text: &str) -> Term {
        let goal = self.goal(&format!("wf {text}"));
        self.asker.terms.child(goal, 0)
    }
    /// What a type has become, as text.
    pub fn show(&mut self, text: &str) -> String {
        let term = self.ty(text);
        let term = self.asker.resolve(term);
        self.of.world.show(&self.asker.terms, term)
    }
}

impl World {
    /// Each impl for any type, `impl<T> Trait for T`, gives way to the other impls of its trait: they specialise it,
    /// and what it says of associated types is not final.
    pub fn let_impls_specialise(&mut self) {
        let is_for_all = |world: &World, id: ImplId| {
            let row = world.impl_(id);
            let arguments = world.terms.children(row.head.erased);
            let mut seen = vec![];
            let is_new = |&t: &Term| {
                !seen.contains(&t) && matches!(world.terms.kind(t), Kind::Param(_)) && {
                    seen.push(t);
                    true
                }
            };
            !row.is_negative && arguments.iter().all(is_new)
        };
        let ids: Vec<ImplId> = self.impl_ids().collect();
        let wide: Vec<ImplId> = ids.iter().copied().filter(|&id| is_for_all(self, id)).collect();
        for id in ids.into_iter().filter(|id| !wide.contains(id)) {
            let (of, is_negative) = (self.impl_(id).of, self.impl_(id).is_negative);
            let wider: Vec<ImplId> = wide
                .iter()
                .copied()
                .filter(|&w| self.impl_(w).of == of && !is_negative)
                .collect();
            if wider.is_empty() {
                continue;
            }
            self.special.insert(of);
            for &wide in &wider {
                let row = self.impls[wide.0 as usize].row.as_mut().expect("it was read");
                row.values.values_mut().for_each(|value| value.is_final = false);
            }
            self.impls[id.0 as usize].row.as_mut().expect("it was read").wider = wider;
        }
    }
}
