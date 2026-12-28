//! Fills the tables from the text of the library and of a case. Not timed, and not for labs.
//!
//! First every item gets its number and its name; then signatures are read, when all names are known.

use crate::macros::{read_macro, starts_item};
use crate::token::{Kind, Mark, Source, Symbol, Symbols, lex};
use crate::ty_parse::TyParser;
use crate::types::{AssocId, MakeTy, Ty, TyKind, Types, Tys};
use crate::world::*;
use rustc_hash::FxHashMap;
use std::ops::Range;

/// The library as cases see it. The oracle checks that the real one says the same.
pub const LIBRARY: &str = include_str!("../library.rs");

type Res<T> = Result<T, String>;

/// What was found of an item in the first round.
struct Found {
    at: u32,
    /// The scope that its type parameters are in.
    inner: ScopeId,
    /// Its tokens, from the word that it starts with (`fn`, `struct`, ..).
    toks: Range<u32>,
    what: What,
}

#[derive(Clone)]
enum What {
    Fn(FnId),
    Adt(AdtId, Vec<Symbol>),
    Trait(TraitId),
    /// `type Name: ..;` in a trait.
    Assoc(TraitId, AssocId),
    Impl(ImplId),
    /// `type Name = ..;` in an impl.
    AssocIs(ImplId, Symbol),
    Const(ConstId),
}

struct Filler {
    world: World,
    /// Kept apart, so that types can be made while names are looked up.
    types: Types,
    found: Vec<Found>,
    /// By token: where the bracket that opens here ends.
    close: Vec<u32>,
    marks: u32,
}

struct Signatures<'a> {
    types: &'a mut Types,
    /// The number of the next `impl Trait`, where one may stand.
    unnamed: Option<u32>,
    also: Vec<Bound>,
}

impl MakeTy for Signatures<'_> {
    fn make(&mut self, kind: TyKind) -> Ty { self.types.add(kind) }
    fn make_list(&mut self, tys: &[Ty]) -> Tys { self.types.add_list(tys) }
    fn hole(&mut self) -> Option<Ty> { None }
    fn assoc(&mut self, _: &World, assoc: AssocId, args: Tys) -> Ty { self.types.add(TyKind::Assoc(assoc, args)) }
    fn impl_trait(&mut self) -> Option<Ty> {
        let n = self.unnamed?;
        self.unnamed = Some(n + 1);
        Some(self.types.add(TyKind::Param(n)))
    }
    fn also(&mut self, bounds: Vec<Bound>) { self.also.extend(bounds) }
    fn shared<'a>(&'a self, _: &'a World) -> &'a Types { self.types }
}

impl World {
    /// `Err`: the case uses something that is not in the subset, with its line.
    pub fn of(case: &str) -> Res<World> {
        let world = World {
            source: Source::new(LIBRARY, case),
            symbols: Symbols::default(),
            lang: Lang::UNSET,
            library_adts: 0,
            library_fns: 0,
            library_traits: 0,
            toks: Vec::new(),
            types: Types::default(),
            scopes: vec![Scope::default(), Scope { parent: Some(ScopeId(0)), ..Scope::default() }],
            bodies: Vec::new(),
            fns: Vec::new(),
            adts: Vec::new(),
            traits: Vec::new(),
            impls: Vec::new(),
            consts: Vec::new(),
            macros: Vec::new(),
            assocs: Vec::new(),
            block_scopes: FxHashMap::default(),
            inherent: FxHashMap::default(),
            impls_of: FxHashMap::default(),
            impls_by_head: FxHashMap::default(),
            blanket: FxHashMap::default(),
        };
        let mut filler = Filler { world, types: Types::default(), found: Vec::new(), close: Vec::new(), marks: 1 << 31 };
        filler.fill(case)?;
        let Filler { mut world, types, .. } = filler;
        world.types = types;
        world.make_indexes();
        Ok(world)
    }

    fn make_indexes(&mut self) {
        for i in 0..self.impls.len() {
            let (id, item) = (ImplId::new(i), &self.impls[i]);
            let head = self.head(self.types.kind(item.self_ty)).expect("a type in the tables is known");
            match item.of {
                None => for &f in &item.fns {
                    self.inherent.entry((head, self.fns[f.index()].name)).or_default().push(f);
                },
                Some((of, _)) => {
                    self.impls_of.entry(of).or_default().push(id);
                    if head == Head::Param { self.blanket.entry(of).or_default().push(id) }
                }
            }
        }
        for (&of, ids) in &self.impls_of {
            for &id in ids {
                let head = self.head(self.types.kind(self.impls[id.index()].self_ty)).expect("known");
                if head != Head::Param { self.impls_by_head.entry((of, head)).or_default().push(id) }
            }
        }
        for ((of, _), ids) in &mut self.impls_by_head {
            ids.extend(self.blanket.get(of).into_iter().flatten());
            ids.sort();
        }
        // A scope comes after its parent.
        let mut declared = vec![Vec::new(); self.scopes.len()];
        for (scope, names) in self.scopes.iter().enumerate() {
            for def in names.names.values() {
                if let Def::Trait(id) = def { declared[scope].push(*id) }
            }
        }
        for (scope, mut traits) in declared.into_iter().enumerate() {
            if traits.is_empty() { continue }
            traits.sort();
            let around = self.scopes[scope].parent.and_then(|p| self.up(p).find_map(|s| s.methods.clone()));
            let mut methods = around.unwrap_or_default();
            for id in traits {
                for &f in &self.traits[id.index()].fns {
                    methods.entry(self.fns[f.index()].name).or_default().push(f);
                }
            }
            self.scopes[scope].methods = Some(methods);
        }
    }

    /// The text of a question and of its answer. Equal in two worlds if nothing that it tells has changed.
    pub fn explain(&self, question: Question) -> (String, String) {
        let no_types = crate::types::OwnTypes::default();
        let types = crate::types::TypesOf { world: self, own: &no_types };
        let ty = |ty: Ty| types.show(ty, &|_| "closure".into());
        let tys = |list: Tys| types.show_all(types.list(list), &|_| "closure".into());
        let scope = |id: ScopeId| self.scopes[id.index()].path.clone();
        let bounds = |bounds: &[Bound]| bounds.iter().map(|bound| match *bound {
            Bound::Trait(of, args) => format!("{}<{}>", self.text(self.traits[of.index()].name), tys(args)),
            Bound::Assoc(assoc, args, is) => format!("{}<{}>={}", self.text(self.assoc(assoc).1), tys(args), ty(is)),
        }).collect::<Vec<_>>().join("+");
        let generics = |of: &Generics| {
            let defaults: Vec<_> = of.defaults.iter().map(|d| d.map_or(String::new(), ty)).collect();
            format!("{} [{}] where {}", of.names.len(), defaults.join(","), bounds(&of.bounds))
        };
        let func = |id: FnId| {
            let func = &self.fns[id.index()];
            let params: Vec<_> = func.params.iter().map(|p| ty(p.ty)).collect();
            let container = match func.container {
                Container::Impl(id) => ty(self.impls[id.index()].self_ty),
                _ => String::new(),
            };
            format!("{container}/{}<{}>({}){}->{} where {}", self.fn_name(id), func.generics.names.len(), params.join(","), func.has_self, ty(func.ret), bounds(&func.generics.bounds))
        };
        let fns = |ids: &[FnId]| ids.iter().map(|id| func(*id)).collect::<Vec<_>>().join("; ");
        let impl_ = |id: ImplId| {
            let item = &self.impls[id.index()];
            let of = item.of.map_or(String::new(), |(of, args)| format!("{}<{}>", self.text(self.traits[of.index()].name), tys(args)));
            let assocs: Vec<_> = item.assocs.iter().map(|(assoc, is)| format!("{}={}", self.text(self.assoc(*assoc).1), ty(*is))).collect();
            format!("impl {of} for {} [{}] where {} {{{}}}", ty(item.self_ty), assocs.join(","), bounds(&item.generics.bounds), fns(&item.fns))
        };
        let adt = |id: AdtId| {
            let adt = &self.adts[id.index()];
            let variants: Vec<_> = adt.variants.iter().map(|v| {
                let fields: Vec<_> = v.fields.iter().map(|f| format!("{}:{}", self.text(f.name), ty(f.ty))).collect();
                format!("{}{:?}({})", self.text(v.name), v.shape, fields.join(","))
            }).collect();
            format!("{}<{}>{{{}}}", self.text(adt.name), generics(&adt.generics), variants.join(","))
        };
        let def = |def: Def| match def {
            Def::Fn(id) => format!("fn {}", func(id)),
            Def::Adt(id) => format!("type {}", self.text(self.adts[id.index()].name)),
            Def::Variant(id, n) => format!("variant {} {n}", self.text(self.adts[id.index()].name)),
            Def::Trait(id) => format!("trait {}", self.text(self.traits[id.index()].name)),
            Def::Const(id) => format!("const {}", self.text(self.consts[id.index()].name)),
            Def::Module(id) => format!("mod {}", scope(id)),
            Def::Macro(id) => format!("macro {}", self.macros[id.index()].rules.len()),
            Def::Param(n) => format!("parameter {n}"),
        };
        match question {
            Question::Name(at, space, name) => (format!("name {} {space:?} {}", scope(at), self.text(name)), self.name(at, space, name).map_or("nothing".into(), def)),
            Question::BlockScope(body, open) => {
                let id = self.block_scope(body, open);
                let mut names: Vec<_> = id.iter().flat_map(|id| &self.scopes[id.index()].names).map(|((_, name), d)| format!("{}: {}", self.text(*name), def(*d))).collect();
                names.sort();
                (format!("block {} {open}", scope(self.body(body).scope)), names.join("; "))
            }
            Question::Bounds(at) => (format!("bounds {}", scope(at)), bounds(self.bounds(at))),
            Question::Fn(id) => {
                let place = match self.fns[id.index()].container {
                    Container::Impl(id) => {
                        let item = &self.impls[id.index()];
                        format!("{} {}", ty(item.self_ty), item.of.map_or(String::new(), |(of, args)| format!("{}<{}>", self.text(self.traits[of.index()].name), tys(args))))
                    }
                    _ => String::new(),
                };
                (format!("fn {place} {}", self.fn_name(id)), func(id))
            }
            Question::Adt(id) => (format!("type {}", self.text(self.adts[id.index()].name)), adt(id)),
            Question::Trait(id) => {
                let item = &self.traits[id.index()];
                (format!("trait {}", self.text(item.name)), {
                    let assocs: Vec<_> = item.assocs.iter().map(|assoc| self.text(self.assoc(*assoc).1)).collect();
                    format!("<{}> {} {} : {}", generics(&item.generics), assocs.join(","), fns(&item.fns), bounds(&item.supers))
                })
            }
            Question::Impl(id) => {
                let item = &self.impls[id.index()];
                (format!("impl {} {:?}", ty(item.self_ty), item.of.map(|(of, args)| (self.text(self.traits[of.index()].name), tys(args)))), impl_(id))
            }
            Question::Const(id) => (format!("const {}", self.text(self.consts[id.index()].name)), ty(self.consts[id.index()].ty)),
            Question::Macro(id) => (format!("macro {}", self.text(self.macros[id.index()].name)), String::new()),
            Question::Inherent(head, name) => (format!("inherent {} {}", self.head_text(head), self.text(name)), fns(self.inherent(head, name))),
            Question::TraitFns(at, name) => (format!("trait fns {} {}", scope(at), self.text(name)), fns(self.trait_fns(at, name))),
            Question::Impls(of, head) => {
                let ids: Vec<_> = self.impls(of, head).iter().map(|id| impl_(*id)).collect();
                (format!("impls {} {}", self.text(self.traits[of.index()].name), head.map_or("any".into(), |h| self.head_text(h))), ids.join("; "))
            }
        }
    }

    /// The answer here to a question that was put to another world, one that differs in names and types of items but
    /// not in their number. `None`: the name in it is not known here.
    pub fn explain_as(&self, other: &World, question: Question) -> Option<String> {
        let name = |sym: Symbol| self.symbols.find(other.text(sym));
        let question = match question {
            Question::Name(scope, space, sym) => Question::Name(scope, space, name(sym)?),
            Question::Inherent(head, sym) => Question::Inherent(head, name(sym)?),
            Question::TraitFns(scope, sym) => Question::TraitFns(scope, name(sym)?),
            other => other,
        };
        Some(self.explain(question).1)
    }

    fn head_text(&self, head: Head) -> String {
        match head {
            Head::Adt(id) => self.text(self.adts[id.index()].name).into(),
            Head::Dyn(id) => format!("dyn {}", self.text(self.traits[id.index()].name)),
            other => format!("{other:?}"),
        }
    }
}

impl Filler {
    fn fill(&mut self, case: &str) -> Res<()> {
        for (scope, text, base) in [(ScopeId(0), LIBRARY, 0), (ScopeId(1), case, LIBRARY.len() as u32)] {
            let from = self.world.toks.len();
            lex(text, base, &mut self.world.symbols, &mut self.world.toks).map_err(|(at, what)| self.located(at, what))?;
            self.find_brackets(from)?;
            self.collect(scope, from as u32..self.world.toks.len() as u32)?;
            if scope == ScopeId(0) {
                self.world.library_adts = self.world.adts.len();
                self.world.library_fns = self.world.fns.len();
                self.world.library_traits = self.world.traits.len();
            }
        }
        let world = &self.world;
        self.world.lang = Lang::find(|name| world.scopes[0].names.get(&(Space::Types, world.symbols.find(name)?)).copied())?;
        // 0: names of parameters. Then signatures, more than once: `T::Name` needs the bounds of T, which may
        // themselves have such names. Only the last round has the right to complain.
        const LAST: usize = 3;
        for round in 0..=LAST {
            for i in 0..self.found.len() {
                let read = self.read_item(i, round == 0);
                if round == LAST { read.map_err(|what| self.located(self.found[i].at, what))? }
            }
            self.elaborate();
        }
        self.derive();
        Ok(())
    }

    fn located(&self, at: u32, what: String) -> String {
        let source = &self.world.source;
        if at < source.case_from {
            format!("library, line {}: {what}", source.text[..at as usize].matches('\n').count() + 1)
        } else {
            format!("line {}: {what}", source.line_col(at).0)
        }
    }

    fn find_brackets(&mut self, from: usize) -> Res<()> {
        self.close.resize(self.world.toks.len(), 0);
        let mut open: Vec<usize> = Vec::new();
        for i in from..self.world.toks.len() {
            let tok = self.world.toks[i];
            if tok.kind.is_open() {
                open.push(i);
            } else if tok.kind.is_close() {
                let start = open.pop().ok_or_else(|| self.located(tok.at, "a bracket closes nothing".into()))?;
                self.close[start] = i as u32;
            }
        }
        match open.pop() {
            Some(i) => Err(self.located(self.world.toks[i].at, "a bracket is open".into())),
            None => Ok(()),
        }
    }

    fn kind(&self, at: u32) -> Kind {
        self.world.toks.get(at as usize).map_or(Kind::End, |t| t.kind)
    }
    fn sym(&self, at: u32) -> Symbol {
        self.world.toks[at as usize].sym
    }

    fn new_scope(&mut self, parent: ScopeId, name: &str) -> ScopeId {
        let parent_path = &self.world.scopes[parent.index()].path;
        let path = format!("{parent_path}/{name}");
        self.world.scopes.push(Scope { parent: Some(parent), path, ..Scope::default() });
        ScopeId::new(self.world.scopes.len() - 1)
    }

    fn declare(&mut self, scope: ScopeId, space: Space, name: Symbol, def: Def) -> Res<()> {
        match self.world.scopes[scope.index()].names.insert((space, name), def) {
            Some(_) if space != Space::Macros => Err(format!("`{}` is there twice", self.world.text(name))),
            _ => Ok(()),
        }
    }

    /// The items of a module, a trait or an impl.
    fn collect(&mut self, scope: ScopeId, range: Range<u32>) -> Res<()> {
        let mut at = range.start;
        while at < range.end {
            at = self.item(scope, at, range.end).map_err(|what| match what.contains("line ") {
                true => what,
                false => self.located(self.world.toks[at as usize].at, what),
            })?;
        }
        Ok(())
    }

    /// Reads one item and returns where it ends.
    fn item(&mut self, scope: ScopeId, start: u32, end: u32) -> Res<u32> {
        let mut at = start;
        let mut derives = Vec::new();
        while self.kind(at) == Kind::Pound {
            let open = at + 1 + u32::from(self.kind(at + 1) == Kind::Not);
            let close = self.close[open as usize];
            match self.world.text(self.sym(open + 1)) {
                "derive" => derives.extend((open + 3..close - 1).filter(|i| self.kind(*i) == Kind::Ident).map(|i| self.sym(i))),
                "cfg" | "cfg_attr" => return Err("`#[cfg]` is left out".into()),
                _ => {}
            }
            at = close + 1;
        }
        if self.kind(at) == Kind::Pub {
            at += 1;
            if self.kind(at) == Kind::OpenParen { at = self.close[at as usize] + 1 }
        }
        let first = at;
        let named = |this: &Self| match this.kind(first + 1) {
            Kind::Ident => Ok(this.sym(first + 1)),
            _ => Err("a name is missing".to_string()),
        };
        // The end: behind the first `;`, or behind the first `{..}`. Neither is within `(..)` or `[..]`.
        let mut stop = at;
        while stop < end && self.kind(stop) != Kind::Semi && self.kind(stop) != Kind::OpenBrace {
            stop = if self.kind(stop).is_open() { self.close[stop as usize] + 1 } else { stop + 1 };
        }
        let braces = self.kind(stop) == Kind::OpenBrace && stop < end;
        let mut done = if braces { self.close[stop as usize] + 1 } else { stop + 1 };
        let what = match self.kind(at) {
            Kind::Semi => return Ok(at + 1),
            Kind::Use => {
                if self.kind(at + 1) != Kind::Ident || self.world.text(self.sym(at + 1)) != "lab" { return Err("`use` is left out".into()) }
                while self.kind(done - 1) != Kind::Semi { done += 1 }
                return Ok(done);
            }
            Kind::Mod => {
                let name = named(self)?;
                let text = self.world.text(name).to_string();
                let module = self.new_scope(scope, &text);
                self.declare(scope, Space::Types, name, Def::Module(module))?;
                self.collect(module, stop + 1..done - 1)?;
                return Ok(done);
            }
            Kind::Fn => {
                let id = self.function(scope, Container::None, at..done, braces.then_some(stop))?;
                return self.declare(scope, Space::Values, named(self)?, Def::Fn(id)).map(|()| done);
            }
            Kind::Struct | Kind::Enum => {
                let name = named(self)?;
                let id = AdtId::new(self.world.adts.len());
                let is_enum = self.kind(at) == Kind::Enum;
                self.declare(scope, Space::Types, name, Def::Adt(id))?;
                let variants = if is_enum { self.variants(stop + 1..done - 1)? } else { vec![self.variant(name, stop.min(end), at)] };
                if !is_enum && variants[0].shape != Shape::Named { self.declare(scope, Space::Values, name, Def::Adt(id))? }
                // The library's `Some` and `Ok` are in scope without their type, as in Rust.
                let text = self.world.text(name);
                if scope == ScopeId(0) && (text == "Option" || text == "Result") {
                    for (i, variant) in variants.iter().enumerate() {
                        self.declare(scope, Space::Values, variant.name, Def::Variant(id, i as u32))?;
                    }
                }
                let mut variants = variants;
                for (n, variant) in variants.iter_mut().enumerate().filter(|(_, v)| v.shape == Shape::Tuple) {
                    variant.constructor = Some(FnId::new(self.world.fns.len()));
                    let container = Container::Constructor(id, n as u32);
                    self.world.fns.push(Func { name: variant.name, generics: Generics::default(), params: Vec::new(), ret: Ty(0), has_self: false, container, body: None });
                }
                self.world.adts.push(Adt { name, generics: Generics::default(), is_enum, variants });
                What::Adt(id, derives)
            }
            Kind::Trait => {
                let name = named(self)?;
                let id = TraitId::new(self.world.traits.len());
                self.declare(scope, Space::Types, name, Def::Trait(id))?;
                self.world.traits.push(Trait { name, generics: Generics::default(), fns: Vec::new(), assocs: Vec::new(), supers: Vec::new() });
                What::Trait(id)
            }
            Kind::Impl => {
                let id = ImplId::new(self.world.impls.len());
                self.world.impls.push(Impl { generics: Generics::default(), self_ty: Ty(0), of: None, fns: Vec::new(), assocs: Vec::new(), derived: false });
                What::Impl(id)
            }
            Kind::Const => {
                let name = named(self)?;
                while done <= end && self.kind(done - 1) != Kind::Semi { done += 1 }
                let id = ConstId::new(self.world.consts.len());
                self.world.consts.push(Const { name, ty: Ty(0), body: None });
                self.declare(scope, Space::Values, name, Def::Const(id))?;
                let equals = (at..done).find(|i| self.kind(*i) == Kind::Eq).ok_or("a constant has a value")?;
                self.world.consts[id.index()].body = Some(self.new_body(Owner::Const(id), scope, equals + 1..done - 1)?);
                What::Const(id)
            }
            Kind::Ident if self.kind(at + 1) == Kind::Not && self.world.text(self.sym(at)) == "macro_rules" => {
                let (name, open) = (self.sym(at + 2), at + 3);
                let close = self.close[open as usize];
                let toks = &self.world.toks[open as usize + 1..close as usize];
                let read = read_macro(name, toks, &self.world.symbols)?;
                let id = MacroId::new(self.world.macros.len());
                self.world.macros.push(read);
                self.declare(scope, Space::Macros, name, Def::Macro(id))?;
                return Ok(close + 1);
            }
            Kind::Ident if self.kind(at + 1) == Kind::Not => {
                let close = self.close[at as usize + 2];
                self.expand_items(scope, at)?;
                return Ok(close + 1);
            }
            other => return Err(format!("no item starts with {other:?} here")),
        };
        let inner = self.new_scope(scope, &format!("{}", self.found.len()));
        if let Kind::Trait | Kind::Struct | Kind::Enum = self.kind(at) {
            let text = self.world.text(named(self)?).to_string();
            self.world.scopes[inner.index()].path = format!("{}/{text}", self.world.scopes[scope.index()].path);
        }
        let members = match what {
            What::Trait(id) => Some(Container::Trait(id)),
            What::Impl(id) => Some(Container::Impl(id)),
            _ => None,
        };
        self.found.push(Found { at: self.world.toks[at as usize].at, inner, toks: at..done, what });
        if let Some(container) = members { self.members(inner, container, stop + 1..done - 1)? }
        Ok(done)
    }

    /// `toks` is the whole function; `block` where its body starts.
    fn function(&mut self, scope: ScopeId, container: Container, toks: Range<u32>, block: Option<u32>) -> Res<FnId> {
        if self.kind(toks.start + 1) != Kind::Ident { return Err("a function has a name".into()) }
        let name = self.sym(toks.start + 1);
        let id = FnId::new(self.world.fns.len());
        self.world.fns.push(Func { name, generics: Generics::default(), params: Vec::new(), ret: Ty(0), has_self: false, container, body: None });
        let text = self.world.text(name).to_string();
        let inner = self.new_scope(scope, &text);
        self.found.push(Found { at: self.world.toks[toks.start as usize].at, inner, toks: toks.clone(), what: What::Fn(id) });
        if let Some(open) = block {
            self.world.fns[id.index()].body = Some(self.new_body(Owner::Fn(id), inner, open..toks.end)?);
        }
        Ok(id)
    }

    fn new_body(&mut self, owner: Owner, scope: ScopeId, toks: Range<u32>) -> Res<BodyId> {
        let id = BodyId::new(self.world.bodies.len());
        self.world.bodies.push(Body { owner, scope, toks: toks.clone() });
        self.blocks(scope, toks)?;
        Ok(id)
    }

    /// Finds the items in all blocks of these tokens.
    fn blocks(&mut self, scope: ScopeId, range: Range<u32>) -> Res<()> {
        let mut at = range.start;
        while at < range.end {
            if self.kind(at) == Kind::Ident && self.kind(at + 1) == Kind::Not && self.kind(at + 2).is_open() {
                at = self.close[at as usize + 2] + 1;
            } else if self.kind(at) == Kind::OpenBrace {
                self.block(scope, at)?;
                at = self.close[at as usize] + 1;
            } else {
                at += 1;
            }
        }
        Ok(())
    }

    fn block(&mut self, around: ScopeId, open: u32) -> Res<()> {
        let end = self.close[open as usize];
        let mut own = None;
        let mut between = open + 1;
        let mut rest = Vec::new();
        let (mut at, mut start) = (open + 1, true);
        while at < end {
            if start && self.item_starts(around, at) {
                let scope = match own {
                    Some(scope) => scope,
                    None => {
                        let scope = self.new_scope(around, &format!("block{}", self.world.block_scopes.len()));
                        self.world.block_scopes.insert(open, scope);
                        *own.insert(scope)
                    }
                };
                rest.push(between..at);
                at = self.item(scope, at, end)?;
                between = at;
                continue;
            }
            if start && self.kind(at) == Kind::Pound {
                at = self.close[at as usize + 1] + 1;
                continue;
            }
            start = matches!(self.kind(at), Kind::Semi | Kind::OpenBrace);
            at = if self.kind(at).is_open() { self.close[at as usize] + 1 } else { at + 1 };
        }
        rest.push(between..end);
        for range in rest { self.blocks(own.unwrap_or(around), range)? }
        Ok(())
    }

    fn item_starts(&self, scope: ScopeId, mut at: u32) -> bool {
        while self.kind(at) == Kind::Pound { at = self.close[at as usize + 1] + 1 }
        if self.kind(at) == Kind::Ident && self.kind(at + 1) == Kind::Not {
            if self.world.text(self.sym(at)) == "macro_rules" { return true }
            // A macro of this very block is seen, as its text comes first.
            let def = self.world.name(scope, Space::Macros, self.sym(at));
            return matches!(def, Some(Def::Macro(id)) if self.world.macros[id.index()].may_give_items);
        }
        starts_item(self.kind(at))
    }

    /// Functions and associated types of a trait or an impl.
    fn members(&mut self, scope: ScopeId, container: Container, range: Range<u32>) -> Res<()> {
        let mut at = range.start;
        while at < range.end {
            while self.kind(at) == Kind::Pound { at = self.close[at as usize + 1] + 1 }
            if self.kind(at) == Kind::Pub {
                at += 1;
                if self.kind(at) == Kind::OpenParen { at = self.close[at as usize] + 1 }
            }
            let mut stop = at;
            while stop < range.end && self.kind(stop) != Kind::Semi && self.kind(stop) != Kind::OpenBrace {
                stop = if self.kind(stop).is_open() { self.close[stop as usize] + 1 } else { stop + 1 };
            }
            let braces = self.kind(stop) == Kind::OpenBrace;
            let done = if braces { self.close[stop as usize] + 1 } else { stop + 1 };
            match (self.kind(at), container) {
                (Kind::Fn, _) => {
                    let id = self.function(scope, container, at..done, braces.then_some(stop))?;
                    match container {
                        Container::Trait(of) => self.world.traits[of.index()].fns.push(id),
                        Container::Impl(of) => self.world.impls[of.index()].fns.push(id),
                        Container::None | Container::Constructor(..) => {}
                    }
                }
                (Kind::Type, Container::Trait(of)) => {
                    let assoc = AssocId::new(self.world.assocs.len());
                    self.world.assocs.push((of, self.sym(at + 1)));
                    self.world.traits[of.index()].assocs.push(assoc);
                    self.found.push(Found { at: self.world.toks[at as usize].at, inner: scope, toks: at..done, what: What::Assoc(of, assoc) });
                }
                (Kind::Type, Container::Impl(of)) => {
                    self.found.push(Found { at: self.world.toks[at as usize].at, inner: scope, toks: at..done, what: What::AssocIs(of, self.sym(at + 1)) });
                }
                (other, _) => return Err(format!("{other:?} in a trait or impl is left out")),
            }
            at = done;
        }
        Ok(())
    }

    /// The items that the macro call at `at` stands for.
    fn expand_items(&mut self, scope: ScopeId, at: u32) -> Res<()> {
        let name = self.sym(at);
        let Some(Def::Macro(id)) = self.world.name(scope, Space::Macros, name) else {
            return Err(format!("no macro `{}`", self.world.text(name)));
        };
        self.marks += 1;
        let mut out = Vec::new();
        let args = self.world.toks(&(at + 3..self.close[at as usize + 2]));
        self.world.macros[id.index()].expand(args, Mark(self.marks), &mut out).ok_or("no rule of the macro fits")?;
        let from = self.world.toks.len();
        self.world.toks.extend(out);
        self.find_brackets(from)?;
        self.collect(scope, from as u32..self.world.toks.len() as u32)
    }

    fn variants(&mut self, range: Range<u32>) -> Res<Vec<Variant>> {
        let mut out = Vec::new();
        let mut at = range.start;
        while at < range.end {
            while self.kind(at) == Kind::Pound { at = self.close[at as usize + 1] + 1 }
            if self.kind(at) != Kind::Ident { return Err("a variant has a name".into()) }
            out.push(self.variant(self.sym(at), at + 1, at));
            at += 1;
            if self.kind(at).is_open() && at < range.end { at = self.close[at as usize] + 1 }
            if at < range.end && self.kind(at) != Kind::Comma { return Err("numbers of variants are left out".into()) }
            at += 1;
        }
        Ok(out)
    }

    /// Behind the name of a struct or enum: where the bracket of its fields or variants is. There are brackets before
    /// it in `<F: Fn(A)>` and in `where F: Fn(A)`; the fields of a `struct S<T>(T) where ..;` stand before the `where`.
    fn fields_at(&self, mut at: u32, end: u32) -> u32 {
        let mut angle = 0;
        while at < end {
            match self.kind(at) {
                Kind::Lt => angle += 1,
                Kind::Shl => angle += 2,
                Kind::Gt => angle -= 1,
                Kind::Shr => angle -= 2,
                Kind::OpenBrace | Kind::OpenParen | Kind::Semi if angle == 0 => break,
                Kind::Where => {
                    while at < end && !matches!(self.kind(at), Kind::OpenBrace | Kind::Semi) { at = if self.kind(at).is_open() { self.close[at as usize] + 1 } else { at + 1 } }
                    break;
                }
                kind if kind.is_open() => at = self.close[at as usize],
                _ => {}
            }
            at += 1;
        }
        at
    }

    /// Shape and names of fields; their types come with the signatures. `at` is where `{`, `(` or neither stands.
    fn variant(&self, name: Symbol, at: u32, item: u32) -> Variant {
        let mut open = at;
        if self.kind(item) == Kind::Struct {
            open = self.fields_at(item + 2, at + 1);
        }
        let shape = match self.kind(open) {
            Kind::OpenBrace => Shape::Named,
            Kind::OpenParen => Shape::Tuple,
            _ => Shape::Unit,
        };
        Variant { name, shape, fields: Vec::new(), constructor: None }
    }

    // Second round.

    /// Runs `read` with a parser of types that begins at `at`; returns where it stopped.
    fn parse<T>(&mut self, scope: ScopeId, at: u32, end: u32, unnamed: Option<u32>, read: impl FnOnce(&mut TyParser<'_, Signatures<'_>>) -> Res<T>) -> Res<(T, u32, Vec<Bound>)> {
        let mut make = Signatures { types: &mut self.types, unnamed, also: Vec::new() };
        let toks = &self.world.toks[..end as usize];
        let mut parser = TyParser { world: &self.world, scope, toks, at: at as usize, half: false, make: &mut make };
        let value = read(&mut parser)?;
        let at = parser.at as u32;
        Ok((value, at, make.also))
    }

    fn param(&mut self, n: usize) -> Ty {
        self.types.add(TyKind::Param(n as u32))
    }

    /// Reads `<..>` at `at` if it is there, and the `where` that follows somewhere before `end`.
    /// Returns where `<..>` ends.
    fn generics(&mut self, scope: ScopeId, outer: Generics, at: u32, end: u32, names_only: bool) -> Res<(Generics, u32)> {
        let mut generics = Generics { outer: outer.names.len(), unnamed: 0, ..outer };
        let mut next = at;
        let mut bounds = Vec::new();
        if self.kind(at) == Kind::Lt {
            next += 1;
            loop {
                // One parameter: up to a `,` or `>` that is its own.
                let start = next;
                let (mut angle, mut colon, mut equals) = (0, None, None);
                loop {
                    match self.kind(next) {
                        Kind::Gt | Kind::Comma if angle == 0 => break,
                        Kind::Lt => angle += 1,
                        Kind::Gt => angle -= 1,
                        Kind::Shr => angle -= 2,
                        Kind::Colon if angle == 0 => colon = Some(next + 1),
                        Kind::Eq if angle == 0 => equals = Some(next + 1),
                        Kind::OpenParen => next = self.close[next as usize],
                        Kind::Const => return Err("const parameters are left out".into()),
                        Kind::End => return Err("`>` is missing".into()),
                        _ => {}
                    }
                    if angle < 0 { break }
                    next += 1;
                }
                if self.kind(start) == Kind::Ident {
                    // With the sign that ends it: it may be the `>>` that also ends the bound.
                    bounds.push((generics.names.len(), colon.map(|colon| colon..next + 1), equals));
                    generics.names.push(self.sym(start));
                    generics.defaults.resize(generics.names.len(), None);
                }
                next += 1;
                if self.kind(next - 1) != Kind::Comma { break }
                if self.kind(next) == Kind::Gt { next += 1; break }
            }
        }
        if names_only {
            for n in generics.outer..generics.names.len() {
                self.world.scopes[scope.index()].names.insert((Space::Types, generics.names[n]), Def::Param(n as u32));
            }
            return Ok((generics, next));
        }
        let mut failed = None;
        for (n, range, default) in bounds {
            let param = self.param(n);
            if let Some(range) = range {
                match self.parse(scope, range.start, range.end, None, |p| p.bounds(param)) {
                    Ok((found, ..)) => generics.bounds.extend(found),
                    Err(what) => failed = Some(what),
                }
            }
            if let Some(default) = default { generics.defaults[n] = Some(self.parse(scope, default, end, None, |p| p.ty())?.0) }
        }
        let mut at = next;
        while at < end && !matches!(self.kind(at), Kind::Where | Kind::OpenBrace | Kind::Semi) {
            at = if self.kind(at).is_open() { self.close[at as usize] + 1 } else { at + 1 };
        }
        if self.kind(at) == Kind::Where && at < end {
            at += 1;
            while at < end && !matches!(self.kind(at), Kind::OpenBrace | Kind::Semi) {
                let one = self.parse(scope, at, end, None, |p| {
                    if p.eat(Kind::Lifetime) {
                        while matches!(p.peek(), Kind::Colon | Kind::Lifetime | Kind::Plus) { p.at += 1 }
                        return Ok(Vec::new());
                    }
                    let ty = p.ty()?;
                    p.expect(Kind::Colon)?;
                    p.bounds(ty)
                });
                match one {
                    Ok((found, stop, _)) => {
                        generics.bounds.extend(found);
                        at = stop;
                    }
                    Err(what) => {
                        failed = Some(what);
                        break;
                    }
                }
                if self.kind(at) != Kind::Comma { break }
                at += 1;
            }
        }
        // What was understood counts already, for the next round.
        self.world.scopes[scope.index()].bounds = generics.bounds.clone();
        failed.map_or(Ok((generics, next)), Err)
    }

    fn read_item(&mut self, i: usize, names_only: bool) -> Res<()> {
        let Found { inner, ref toks, ref what, .. } = self.found[i];
        let (toks, what) = (toks.clone(), what.clone());
        let (start, end) = (toks.start, toks.end);
        match what {
            What::Fn(id) => {
                let outer = match self.world.fns[id.index()].container {
                    Container::None | Container::Constructor(..) => Generics::default(),
                    Container::Impl(id) => self.world.impls[id.index()].generics.clone(),
                    Container::Trait(id) => self.world.traits[id.index()].generics.clone(),
                };
                let (mut generics, at) = self.generics(inner, outer, start + 2, end, names_only)?;
                if names_only {
                    self.world.fns[id.index()].generics = generics;
                    return Ok(());
                }
                let first = generics.names.len() as u32;
                if self.kind(at) != Kind::OpenParen { return Err("`(` is missing".into()) }
                let close = self.close[at as usize];
                let read = |p: &mut TyParser<'_, Signatures<'_>>| {
                    let mut params = Vec::new();
                    let mut has_self = false;
                    p.at += 1;
                    while p.at < close as usize {
                        let from = p.at;
                        let by_ref = p.eat(Kind::And);
                        p.eat(Kind::Lifetime);
                        let mutable = p.eat(Kind::Mut);
                        if p.eat(Kind::SelfValue) {
                            has_self = true;
                            let pattern = if by_ref { p.at - 1 } else { from } as u32..p.at as u32;
                            let of_self = p.world.self_ty(p.scope).ok_or("no `Self` here")?;
                            let ty = if by_ref { p.make.make(TyKind::Ref { mutable, to: of_self }) } else if p.eat(Kind::Colon) { p.ty()? } else { of_self };
                            params.push(Param { pattern, ty });
                        } else {
                            p.at = from;
                            while p.peek() != Kind::Colon {
                                if p.at >= close as usize { return Err("a parameter has a type".to_string()) }
                                p.at = if p.peek().is_open() { crate::token::closing(p.toks, p.at).ok_or("open")? + 1 } else { p.at + 1 };
                            }
                            let pattern = from as u32..p.at as u32;
                            p.at += 1;
                            params.push(Param { pattern, ty: p.ty()? });
                        }
                        if !p.eat(Kind::Comma) { break }
                    }
                    p.expect(Kind::CloseParen)?;
                    // `impl Trait` as a result is left out.
                    p.make.unnamed = p.make.unnamed.map(|n| n | 1 << 31);
                    let ret = if p.peek() == Kind::Arrow && p.toks[p.at + 1].kind == Kind::Impl { Err("`impl Trait` as a result is left out".into()) } else { p.result() }?;
                    Ok((params, has_self, ret, p.make.unnamed.unwrap_or(0) & !(1 << 31)))
                };
                let ((params, has_self, ret, last), _, also) = self.parse(inner, at, end, Some(first), read)?;
                let word = self.sym(start);
                generics.names.resize(last as usize, word);
                generics.defaults.resize(last as usize, None);
                generics.unnamed = (last - first) as usize;
                generics.bounds.extend(also);
                self.world.scopes[inner.index()].bounds = generics.bounds.clone();
                let func = &mut self.world.fns[id.index()];
                (func.generics, func.params, func.has_self, func.ret) = (generics, params, has_self, ret);
            }
            What::Adt(id, _) => {
                let (generics, at) = self.generics(inner, Generics::default(), start + 2, end, names_only)?;
                let count = generics.names.len();
                self.world.adts[id.index()].generics = generics;
                if names_only { return Ok(()) }
                let args: Vec<Ty> = (0..count).map(|n| self.param(n)).collect();
                let args = self.types.add_list(&args);
                self.world.scopes[inner.index()].self_ty = Some(self.types.add(TyKind::Adt(id, args)));
                let open = self.fields_at(at, end);
                if !self.world.adts[id.index()].is_enum {
                    let fields = self.fields(inner, open, end)?;
                    self.world.adts[id.index()].variants[0].fields = fields;
                    self.constructors(id, inner);
                    return Ok(());
                }
                let mut at = open + 1;
                for n in 0..self.world.adts[id.index()].variants.len() {
                    while self.kind(at) == Kind::Pound { at = self.close[at as usize + 1] + 1 }
                    let fields = self.fields(inner, at + 1, end)?;
                    self.world.adts[id.index()].variants[n].fields = fields;
                    at += 1;
                    if self.kind(at).is_open() { at = self.close[at as usize] + 1 }
                    at += 1;
                }
                self.constructors(id, inner);
            }
            What::Trait(id) => {
                let itself = Generics { names: vec![self.sym(start)], defaults: vec![None], ..Generics::default() };
                let (mut generics, at) = self.generics(inner, itself, start + 2, end, names_only)?;
                generics.outer = 0;
                let args: Vec<Ty> = (0..generics.names.len()).map(|n| self.param(n)).collect();
                self.world.scopes[inner.index()].self_ty = Some(args[0]);
                let list = self.types.add_list(&args);
                generics.bounds.insert(0, Bound::Trait(id, list));
                self.world.scopes[inner.index()].bounds = generics.bounds.clone();
                self.world.traits[id.index()].generics = generics;
                self.world.traits[id.index()].supers.clear();
                if !names_only && self.kind(at) == Kind::Colon {
                    let (supers, ..) = self.parse(inner, at + 1, end, None, |p| p.bounds(args[0]))?;
                    self.world.traits[id.index()].supers = supers;
                }
            }
            What::Assoc(of, assoc) => {
                if names_only || self.kind(start + 2) != Kind::Colon { return Ok(()) }
                let args: Vec<Ty> = (0..self.world.traits[of.index()].generics.names.len()).map(|n| self.param(n)).collect();
                let args = self.types.add_list(&args);
                let ty = self.types.add(TyKind::Assoc(assoc, args));
                let (bounds, ..) = self.parse(inner, start + 3, end, None, |p| p.bounds(ty))?;
                self.world.traits[of.index()].supers.extend(bounds);
            }
            What::Impl(id) => {
                let (generics, at) = self.generics(inner, Generics::default(), start + 1, end, names_only)?;
                self.world.impls[id.index()].generics = generics;
                if names_only { return Ok(()) }
                let mut look = at;
                let mut angle = 0;
                while look < end && !matches!(self.kind(look), Kind::OpenBrace | Kind::Where) && !(self.kind(look) == Kind::For && angle == 0) {
                    angle += match self.kind(look) { Kind::Lt => 1, Kind::Gt => -1, Kind::Shr => -2, _ => 0 };
                    look += 1;
                }
                if self.kind(look) == Kind::For {
                    let (self_ty, ..) = self.parse(inner, look + 1, end, None, |p| p.ty())?;
                    self.world.scopes[inner.index()].self_ty = Some(self_ty);
                    let ((of, args, _), ..) = self.parse(inner, at, look, None, |p| p.trait_ref(Some(self_ty)))?;
                    let args = self.types.add_list(&args);
                    let item = &mut self.world.impls[id.index()];
                    (item.self_ty, item.of) = (self_ty, Some((of, args)));
                } else {
                    let (self_ty, ..) = self.parse(inner, at, end, None, |p| p.ty())?;
                    self.world.scopes[inner.index()].self_ty = Some(self_ty);
                    self.world.impls[id.index()].self_ty = self_ty;
                }
            }
            What::AssocIs(id, name) => {
                if names_only { return Ok(()) }
                let (ty, ..) = self.parse(inner, start + 3, end, None, |p| p.ty())?;
                let (of, _) = self.world.impls[id.index()].of.ok_or("a type in an inherent impl")?;
                let (assoc, _) = self.world.assoc_named(of, name).ok_or("the trait has no such type")?;
                let assocs = &mut self.world.impls[id.index()].assocs;
                assocs.retain(|(a, _)| *a != assoc);
                assocs.push((assoc, ty));
            }
            What::Const(id) => {
                if names_only { return Ok(()) }
                if self.kind(start + 2) != Kind::Colon { return Err("a constant has a type".into()) }
                self.world.consts[id.index()].ty = self.parse(inner, start + 3, end, None, |p| p.ty())?.0;
            }
        }
        Ok(())
    }

    /// Signatures of the constructors, once the fields are known.
    fn constructors(&mut self, id: AdtId, scope: ScopeId) {
        let ret = self.world.scopes[scope.index()].self_ty.expect("set before");
        let adt = &self.world.adts[id.index()];
        for variant in &adt.variants {
            let Some(f) = variant.constructor else { continue };
            let func = &mut self.world.fns[f.index()];
            func.params = variant.fields.iter().map(|field| Param { pattern: 0..0, ty: field.ty }).collect();
            (func.generics, func.ret) = (adt.generics.clone(), ret);
        }
    }

    /// The fields in the brackets at `open`, if there are brackets.
    fn fields(&mut self, scope: ScopeId, open: u32, end: u32) -> Res<Vec<Field>> {
        let named = match self.kind(open) {
            Kind::OpenBrace => true,
            Kind::OpenParen => false,
            _ => return Ok(Vec::new()),
        };
        let close = self.close[open as usize] as usize;
        let read = |p: &mut TyParser<'_, Signatures<'_>>| {
            let mut fields = Vec::new();
            p.at += 1;
            while p.at < close {
                while p.eat(Kind::Pound) { p.at = crate::token::closing(p.toks, p.at).ok_or("open")? + 1 }
                if p.eat(Kind::Pub) && p.peek() == Kind::OpenParen { p.at = crate::token::closing(p.toks, p.at).ok_or("open")? + 1 }
                let name = if named { Some(p.ident()?) } else { None };
                if named { p.expect(Kind::Colon)? }
                fields.push((name, p.ty()?));
                if !p.eat(Kind::Comma) { break }
            }
            if p.at == close { Ok(fields) } else { Err("a field is not understood".to_string()) }
        };
        let (fields, ..) = self.parse(scope, open, end, None, read)?;
        Ok(fields.into_iter().enumerate().map(|(n, (name, ty))| {
            Field { name: name.unwrap_or_else(|| self.world.symbols.intern(&n.to_string())), ty }
        }).collect())
    }

    /// Adds supertraits, and what traits say of their associated types, wherever a bound is in force.
    fn elaborate(&mut self) {
        for i in 0..self.world.traits.len() {
            let supers = self.world.traits[i].supers.clone();
            self.world.traits[i].supers = self.closed(supers);
        }
        for i in 0..self.world.scopes.len() {
            if self.world.scopes[i].bounds.is_empty() { continue }
            let bounds = self.world.scopes[i].bounds.clone();
            self.world.scopes[i].bounds = self.closed(bounds);
        }
    }

    fn closed(&mut self, mut bounds: Vec<Bound>) -> Vec<Bound> {
        let mut next = 0;
        while next < bounds.len() {
            if let Bound::Trait(of, args) = bounds[next] {
                let args = self.types.list(args).to_vec();
                for bound in self.world.traits[of.index()].supers.clone() {
                    let bound = match bound {
                        Bound::Trait(of, tys) => Bound::Trait(of, self.types.subst_list(tys, &args)),
                        Bound::Assoc(assoc, tys, ty) => Bound::Assoc(assoc, self.types.subst_list(tys, &args), self.types.subst(ty, &args)),
                    };
                    // `type IntoIter: Iterator` says something of a type of a type, and so on without end.
                    if !bounds.contains(&bound) && bounds.len() < 64 { bounds.push(bound) }
                }
            }
            next += 1;
        }
        bounds
    }

    /// The impls of `#[derive(..)]`. Traits that the library does not have are passed over.
    fn derive(&mut self) {
        for i in 0..self.found.len() {
            let What::Adt(id, derives) = self.found[i].what.clone() else { continue };
            let self_ty = self.world.scopes[self.found[i].inner.index()].self_ty.expect("read");
            for name in derives {
                let Some(Def::Trait(of)) = self.world.name(ScopeId(0), Space::Types, name) else { continue };
                let mut generics = self.world.adts[id.index()].generics.clone();
                let args = |types: &mut Types, ty: Ty, count: usize| types.add_list(&vec![ty; count]);
                // `PartialEq<Rhs = Self>` has two arguments, both the type itself.
                let count = self.world.traits[of.index()].generics.names.len();
                for n in 0..generics.names.len() {
                    let param = self.param(n);
                    generics.bounds.push(Bound::Trait(of, args(&mut self.types, param, count)));
                }
                let of = Some((of, args(&mut self.types, self_ty, count)));
                self.world.impls.push(Impl { generics, self_ty, of, fns: Vec::new(), assocs: Vec::new(), derived: true });
            }
        }
    }
}
