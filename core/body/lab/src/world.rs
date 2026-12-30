//! The door as the lab has it: all that the driver wrote down of a crate and of those it sees.

use derust_body::door::{Defaults, Door};
use derust_body::items::*;
use derust_body::problem::Missing;
use derust_body::token::{LiteralRead, Symbol, Symbols, Tok};
use derust_body::types::{AssocId, OpaqueId};
use derust_traits::env::Envs;
use derust_traits::heads::Bucket;
use derust_traits::ids::{CoroutineId, Crates, Item};
use derust_traits::items::{self, Items, Scheme};
use derust_traits::known::{Known, Mode, Rules};
use derust_traits::term::Global;
use derust_traits_world::ItemNumber;
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Default)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub names: FxHashMap<(Space, Symbol), Def>,
    /// The traits in scope that have an item of this name.
    pub traits: FxHashMap<Symbol, Vec<TraitId>>,
}

pub struct World {
    /// What the solver knows.
    pub w: derust_traits_world::World,
    pub text: String,
    pub symbols: Symbols,
    pub lang: Lang,
    pub krate: CrateId,
    pub sees: Crates,
    pub toks: Vec<Tok>,
    pub scopes: Vec<Scope>,
    pub modules: FxHashMap<(ModuleId, Space, Symbol), Def>,
    pub bodies: Vec<Body>,
    /// Whose they are.
    pub items_of_bodies: Vec<ItemNumber>,
    pub fns: FxHashMap<FnId, Func>,
    pub adts: FxHashMap<AdtId, Adt>,
    pub traits: FxHashMap<TraitId, Trait>,
    pub inherents: FxHashMap<ImplId, Inherent>,
    pub consts: FxHashMap<ConstId, Const>,
    pub qualities: FxHashMap<ConstId, Qualities>,
    pub aliases: FxHashMap<AliasId, Alias>,
    pub inherent: FxHashMap<(Head, Symbol), Vec<Member>>,
    /// Names of methods that take `Self` in a way of their own, as `self: Rc<Self>`: a type may have such a method for
    /// the sake of what it leads to.
    pub odd_methods: FxHashSet<Symbol>,
    /// By item and parameter: what it is if it is left out.
    pub defaults: FxHashMap<(ItemNumber, u32), Scheme>,
    pub edition: u32,
    pub features: FxHashSet<Symbol>,
    /// How many coroutines bodies have had so far.
    pub coroutines: AtomicU32,
}
/// The number of a coroutine that a body has: from here on, and then so many for each, one of which is its own.
const OWN_COROUTINES: u32 = 1 << 30;
static OF_FORM: [items::Coroutine; 8] = {
    use items::CoroutineKind::{Async, AsyncGen, Coroutine, Gen};
    const fn form(kind: items::CoroutineKind, is_movable: bool) -> items::Coroutine {
        items::Coroutine { kind, is_movable, hidden: Vec::new() }
    }
    [
        form(Async, false),
        form(Async, true),
        form(Gen, false),
        form(Gen, true),
        form(AsyncGen, false),
        form(AsyncGen, true),
        form(Coroutine, false),
        form(Coroutine, true),
    ]
};
impl World {
    pub fn global(&self) -> &Global {
        self.w.terms()
    }
    /// The path of the function or constant that a body belongs to.
    pub fn name_of(&self, body: BodyId) -> &str {
        self.w.path(self.items_of_bodies[body.index()])
    }
    pub fn bodies(&self) -> impl ExactSizeIterator<Item = BodyId> + use<> {
        (0..self.bodies.len()).map(BodyId::new)
    }
    fn up(&self, scope: ScopeId) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(&self.scopes[scope.index()]), |s| s.parent.map(|p| &self.scopes[p.index()]))
    }
}

impl Items for World {
    fn terms(&self) -> &Global {
        self.w.terms()
    }
    fn envs(&self) -> &Envs {
        self.w.envs()
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        self.w.known(rules, mode)
    }
    fn trait_(&self, id: TraitId) -> Option<&items::Trait> {
        self.w.trait_(id)
    }
    fn assoc(&self, id: AssocId) -> Option<&items::Assoc> {
        self.w.assoc(id)
    }
    fn adt(&self, id: AdtId) -> Option<&items::Adt> {
        self.w.adt(id)
    }
    fn opaque(&self, id: OpaqueId) -> Option<&items::Opaque> {
        self.w.opaque(id)
    }
    fn signature(&self, id: FnId) -> Option<&items::FnItem> {
        self.w.signature(id)
    }
    fn coroutine(&self, id: CoroutineId) -> Option<&items::Coroutine> {
        match id.0.checked_sub(OWN_COROUTINES) {
            Some(own) => Some(&OF_FORM[own as usize % OF_FORM.len()]),
            None => self.w.coroutine(id),
        }
    }
    fn impl_(&self, id: ImplId) -> &items::Impl {
        self.w.impl_(id)
    }
    fn impls(&self, of: TraitId, head: Option<Head>) -> &Bucket {
        self.w.impls(of, head)
    }
    fn has_special(&self, of: TraitId) -> bool {
        self.w.has_special(of)
    }
    fn lang(&self) -> &items::Lang {
        self.w.lang()
    }
    fn crate_of(&self, item: Item) -> CrateId {
        self.w.crate_of(item)
    }
    fn name(&self, item: Item) -> String {
        self.w.name(item)
    }
}

impl Door for World {
    fn new_coroutine(&self, of: items::Coroutine) -> CoroutineId {
        let form = OF_FORM.iter().position(|form| *form == of).expect("all are there") as u32;
        let count = self.coroutines.fetch_add(1, Ordering::Relaxed);
        CoroutineId(OWN_COROUTINES + count * OF_FORM.len() as u32 + form)
    }
    fn name(&self, from: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        self.up(from).find_map(|scope| scope.names.get(&(space, name)).copied())
    }
    fn within(&self, _: Option<ScopeId>, module: ModuleId, space: Space, name: Symbol) -> Option<Def> {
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
        &self.fns[&id]
    }
    fn adt(&self, id: AdtId) -> &Adt {
        &self.adts[&id]
    }
    fn trait_(&self, id: TraitId) -> &Trait {
        &self.traits[&id]
    }
    fn const_(&self, id: ConstId) -> &Const {
        &self.consts[&id]
    }
    fn qualities(&self, id: ConstId) -> Result<Qualities, Missing> {
        self.qualities.get(&id).copied().ok_or(Missing::ConstantByValue)
    }
    fn alias(&self, id: AliasId) -> &Alias {
        &self.aliases[&id]
    }
    fn inherent_impl(&self, id: ImplId) -> &Inherent {
        &self.inherents[&id]
    }
    fn default_of(&self, item: Defaults, param: u32) -> Option<Scheme> {
        let item = match item {
            Defaults::Adt(id) => Item::Adt(id),
            Defaults::Trait(id) => Item::Trait(id),
            Defaults::Alias(id) => Item::Alias(id),
        };
        self.defaults.get(&(self.w.number_of(item), param)).copied()
    }
    /// As rustc has it: by the hash of the trait's path.
    fn auto_trait_order(&self, id: TraitId) -> u128 {
        self.w.hash_of(self.w.number_of(Item::Trait(id)))
    }

    fn body(&self, id: BodyId) -> &Body {
        &self.bodies[id.index()]
    }
    fn tokens(&self, of: &Range<u32>, to: &mut Vec<Tok>) {
        to.extend_from_slice(&self.toks[of.start as usize..of.end as usize])
    }
    fn text(&self, of: Symbol) -> &str {
        self.symbols.text(of)
    }
    fn literal(&self, of: Symbol) -> Option<LiteralRead<'_>> {
        self.symbols.literal_of(of).map(LiteralRead::Kept)
    }
    fn symbol(&self, text: &str) -> Option<Symbol> {
        self.symbols.find(text)
    }
    fn lang(&self) -> &Lang {
        &self.lang
    }
    fn reaches(&self, _: ScopeId, module: ModuleId) -> bool {
        module.0 == self.krate.0
    }
    fn krate(&self) -> CrateId {
        self.krate
    }
    fn sees(&self) -> &Crates {
        &self.sees
    }
    fn edition(&self) -> u32 {
        self.edition
    }
    fn has_feature(&self, _: ScopeId, name: Symbol) -> bool {
        self.features.contains(&name)
    }
}
