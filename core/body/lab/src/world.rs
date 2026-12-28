//! The door as the lab has it: all that the driver wrote down of a crate and of those it sees.

use derust_body::door::{Defaults, Door};
use derust_body::items::*;
use derust_body::problem::Missing;
use derust_body::token::{Symbol, Symbols, Tok};
use derust_body::types::{Ty, D};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::{Deref, Range};
use traits::term::Global;
use traits::world::ByItem;

#[derive(Default)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub names: FxHashMap<(Space, Symbol), Def>,
    /// The traits in scope that have an item of this name.
    pub traits: FxHashMap<Symbol, Vec<TraitId>>,
}

pub struct World {
    /// What the solver knows.
    pub w: traits::world::World,
    pub text: String,
    pub symbols: Symbols,
    pub lang: Lang,
    pub krate: u32,
    pub sees: Vec<bool>,
    pub toks: Vec<Tok>,
    pub scopes: Vec<Scope>,
    pub modules: FxHashMap<(ModuleId, Space, Symbol), Def>,
    pub bodies: Vec<Body>,
    pub fns: ByItem<Func>,
    pub adts: ByItem<Adt>,
    pub traits: ByItem<Trait>,
    pub inherents: ByItem<Inherent>,
    pub consts: ByItem<Const>,
    pub qualities: FxHashMap<D, Qualities>,
    pub aliases: ByItem<Alias>,
    pub inherent: FxHashMap<(Head, Symbol), Vec<Member>>,
    /// Names of methods that take `Self` in a way of their own, as `self: Rc<Self>`: a type may have such a method for
    /// the sake of what it leads to.
    pub odd_methods: FxHashSet<Symbol>,
    /// By item and parameter: what it is if it is left out.
    pub defaults: FxHashMap<(u32, u32), Ty>,
    pub edition: u32,
}
/// Of the solver's world, terms and items are used as they are there.
impl Deref for World {
    type Target = traits::world::World;
    fn deref(&self) -> &Self::Target {
        &self.w
    }
}

impl World {
    pub fn global(&self) -> &Global {
        &self.w.g
    }
    pub fn bodies(&self) -> impl ExactSizeIterator<Item = BodyId> + use<> {
        (0..self.bodies.len()).map(BodyId::new)
    }
    fn up(&self, scope: ScopeId) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(&self.scopes[scope.index()]), |s| s.parent.map(|p| &self.scopes[p.index()]))
    }
}

impl Door for World {
    fn solver(&self) -> &traits::world::World {
        &self.w
    }
    fn name(&self, from: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        self.up(from).find_map(|scope| scope.names.get(&(space, name)).copied())
    }
    fn within(&self, module: ModuleId, space: Space, name: Symbol) -> Option<Def> {
        self.modules.get(&(module, space, name)).copied()
    }
    fn traits_with(&self, from: ScopeId, name: Symbol) -> &[TraitId] {
        self.up(from).find_map(|scope| scope.traits.get(&name)).map_or(&[], |v| v)
    }
    fn inherent(&self, head: Head, name: Symbol) -> &[Member] {
        self.inherent.get(&(head, name)).map_or(&[], |v| v)
    }
    fn has_odd_method(&self, name: Symbol) -> bool {
        self.odd_methods.contains(&name)
    }

    fn func(&self, id: FnId) -> &Func {
        &self.fns[&D(id.0)]
    }
    fn adt(&self, id: AdtId) -> &Adt {
        &self.adts[&D(id.0)]
    }
    fn trait_(&self, id: TraitId) -> &Trait {
        &self.traits[&D(id.0)]
    }
    fn const_(&self, id: ConstId) -> &Const {
        &self.consts[&D(id.0)]
    }
    fn qualities(&self, id: ConstId) -> Result<Qualities, Missing> {
        self.qualities.get(&D(id.0)).copied().ok_or(Missing::ConstantByValue)
    }
    fn alias(&self, id: AliasId) -> &Alias {
        &self.aliases[&D(id.0)]
    }
    fn inherent_impl(&self, id: ImplId) -> &Inherent {
        &self.inherents[&D(id.0)]
    }
    fn default_of(&self, item: Defaults, param: u32) -> Option<Ty> {
        // Items of all kinds are numbered together here.
        let (Defaults::Adt(AdtId(n)) | Defaults::Trait(TraitId(n)) | Defaults::Alias(AliasId(n))) = item;
        self.defaults.get(&(n, param)).copied()
    }
    /// As rustc has it: by the hash of the trait's path.
    fn auto_trait_order(&self, id: TraitId) -> u128 {
        self.w.defs[id.0 as usize].hash
    }

    fn body(&self, id: BodyId) -> &Body {
        &self.bodies[id.index()]
    }
    fn tokens(&self, of: &Range<u32>) -> &[Tok] {
        &self.toks[of.start as usize..of.end as usize]
    }
    fn symbols(&self) -> &Symbols {
        &self.symbols
    }
    fn lang(&self) -> &Lang {
        &self.lang
    }
    fn krate(&self) -> u32 {
        self.krate
    }
    fn sees(&self) -> &[bool] {
        &self.sees
    }
    fn edition(&self) -> u32 {
        self.edition
    }
}
