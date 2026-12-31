//! What a project says about traits, as rustc wrote it into files: an implementation of `Items` for tests.
//!  The files come from the driver in `designs/traits/lab-tuned/dump`. `NAME.world` has the items of a crate, and
//! questions that rustc asked of finished code; `NAME.play` has those that its type checker asked, body by body. Beside
//! each lie the answers of rustc's solvers, `.old` and `.new`.
pub mod asked;
mod by_item;
mod read;
mod rows;
pub mod text;
pub mod variance;

use by_item::ByItem;
use derust_traits::{
    env::Envs,
    heads::{Bucket, Head},
    ids::*,
    items::*,
    known::{Known, Mode, Rules},
    term::*,
    terms::Terms,
};
pub use read::Words;
use rustc_hash::{FxHashMap, FxHashSet};

/// An item by its place in `World::items`. The numbers that the solver sees are the same, but for impls.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct ItemNumber(pub u32);

#[derive(Debug)]
struct ItemInfo {
    hash: u128,
    path: Box<str>,
    krate: CrateId,
}

pub struct World {
    terms: Global,
    notes: Notes,
    /// Names of lifetimes that only signatures have, and what rustc shows of constants that are no numbers.
    texts: FxHashMap<Box<str>, u32>,
    envs: Envs,
    known: [Known; Known::TABLES],
    lang: Lang,

    items: Vec<ItemInfo>,
    by_hash: FxHashMap<u128, ItemNumber>,
    traits: ByItem<TraitId, Trait>,
    assocs: ByItem<AssocId, Assoc>,
    adts: ByItem<AdtId, Adt>,
    opaques: ByItem<OpaqueId, Opaque>,
    functions: ByItem<FnId, FnItem>,
    coroutines: ByItem<CoroutineId, Coroutine>,
    /// An impl that another one names has a number before it is read.
    impls: Vec<ImplRow>,
    impl_ids: FxHashMap<ItemNumber, ImplId>,
    by_head: FxHashMap<(TraitId, Head), Bucket>,
    blanket: ByItem<TraitId, Bucket>,
    special: FxHashSet<TraitId>,
    no_impls: Bucket,

    crates: FxHashMap<u64, CrateId>,
    /// By the name of a file, which is also that of the crate it is about.
    sees: FxHashMap<Box<str>, Crates>,
    crate_names: FxHashMap<CrateId, Box<str>>,
    item_envs: FxHashMap<ItemNumber, EnvId>,
    /// What these leave out: `T: 'a` and `'a: 'b`.
    item_outlives: FxHashMap<ItemNumber, Vec<Scheme>>,

    /// Whether those who ask note what they read, as in a process that takes in edits.
    pub note_reads: bool,
}

struct ImplRow {
    item: ItemNumber,
    row: Option<Impl>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        let terms = Global::new();
        World {
            envs: Envs::new(&terms, None),
            terms,
            notes: Notes::default(),
            texts: FxHashMap::default(),
            known: Known::tables(),
            lang: Lang::default(),
            items: vec![ItemInfo { hash: 0, path: "?".into(), krate: CrateId(0) }],
            by_hash: FxHashMap::default(),
            traits: ByItem::default(),
            assocs: ByItem::default(),
            adts: ByItem::default(),
            opaques: ByItem::default(),
            functions: ByItem::default(),
            coroutines: ByItem::default(),
            impls: vec![],
            impl_ids: FxHashMap::default(),
            by_head: FxHashMap::default(),
            blanket: ByItem::default(),
            special: FxHashSet::default(),
            no_impls: Bucket::default(),
            crates: FxHashMap::default(),
            sees: FxHashMap::default(),
            crate_names: FxHashMap::default(),
            item_envs: FxHashMap::default(),
            item_outlives: FxHashMap::default(),
            note_reads: false,
        }
    }

    pub fn path(&self, item: ItemNumber) -> &str {
        &self.items[item.0 as usize].path
    }
    /// All items with their paths, in the order in which the files name them.
    pub fn paths(&self) -> impl Iterator<Item = (ItemNumber, &str)> {
        self.items
            .iter()
            .enumerate()
            .map(|(i, item)| (ItemNumber(i as u32), &*item.path))
    }
    pub fn krate_of(&self, item: ItemNumber) -> CrateId {
        self.items[item.0 as usize].krate
    }
    /// The hash by which rustc knows it.
    pub fn hash_of(&self, item: ItemNumber) -> u128 {
        self.items[item.0 as usize].hash
    }
    /// The name of a lifetime that only the signature of a function names.
    pub fn name_of_lifetime(&self, lifetime: Term) -> Option<&str> {
        let Kind::Named(n) = self.terms.kind(lifetime) else {
            return None;
        };
        let number = n.checked_sub(read::FIRST_LATE)?;
        let (text, _) = self.texts.iter().find(|text| *text.1 == number)?;
        let (_, name) = text.split_once(':')?;
        self.path(ItemNumber(name.parse().ok()?)).rsplit("::").next()
    }
    /// A term as text, with the last parts of paths.
    pub fn show(&self, terms: &Terms, term: Term) -> String {
        terms.show(term, &|item| self.name(item))
    }
    /// The bounds in scope within an item.
    pub fn env_of(&self, item: ItemNumber) -> EnvId {
        self.item_envs.get(&item).copied().unwrap_or(Envs::EMPTY)
    }
    /// What an item demands of lifetimes, which is not among its bounds in scope.
    pub fn outlives_of(&self, item: ItemNumber) -> &[Scheme] {
        self.item_outlives.get(&item).map_or(&[], |all| all)
    }
    pub fn impl_ids(&self) -> impl Iterator<Item = ImplId> + '_ {
        (0..self.impls.len() as u32)
            .map(ImplId)
            .filter(|&id| self.impl_row(id).is_some())
    }
    fn impl_row(&self, id: ImplId) -> Option<&Impl> {
        self.impls[id.0 as usize].row.as_ref()
    }
    /// The number of an impl that has been read.
    pub fn impl_id(&self, item: ItemNumber) -> Option<ImplId> {
        self.impl_ids.get(&item).copied().filter(|&id| self.impl_row(id).is_some())
    }
    /// The number of an impl, also of one that is only read later, or that is of no trait and so has no row here.
    pub fn number_impl(&mut self, item: ItemNumber) -> ImplId {
        let impls = &mut self.impls;
        *self.impl_ids.entry(item).or_insert_with(|| {
            impls.push(ImplRow { item, row: None });
            ImplId(impls.len() as u32 - 1)
        })
    }
    pub fn impl_item(&self, id: ImplId) -> ItemNumber {
        self.impls[id.0 as usize].item
    }
    /// What the crate of a file sees.
    pub fn seen_from(&self, file: &str) -> Option<&Crates> {
        self.sees.get(file)
    }
    /// The first 64 bits of the hash of a crate's items say which crate it is.
    pub fn crate_with(&self, id: u64) -> Option<CrateId> {
        self.crates.get(&id).copied()
    }
    /// The crate of the file with this name, with or without its version.
    pub fn crate_named(&self, name: &str) -> Option<(CrateId, &str)> {
        let named = |file: &str| file == name || file.split('@').next() == Some(name);
        self.crate_names
            .iter()
            .find(|(_, file)| named(file))
            .map(|(&id, file)| (id, &**file))
    }
    pub fn summary(&self) -> String {
        let (crates, traits, adts) = (self.crates.len(), self.traits.len(), self.adts.len());
        format!(
            "{crates} crates, {traits} traits, {} impls, {adts} types, {} terms",
            self.impl_ids().count(),
            self.terms.len()
        )
    }

    /// Forgets all answers.
    pub fn forget(&mut self) {
        self.notes = Notes::default();
        self.known = Known::tables();
    }
}

impl Items for World {
    fn terms(&self) -> &Global {
        &self.terms
    }
    fn notes(&self) -> &Notes {
        &self.notes
    }
    fn envs(&self) -> &Envs {
        &self.envs
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        &self.known[Known::index(rules, mode)]
    }
    #[inline]
    fn trait_(&self, id: TraitId) -> Option<&Trait> {
        self.traits.get(id)
    }
    #[inline]
    fn assoc(&self, id: AssocId) -> Option<&Assoc> {
        self.assocs.get(id)
    }
    #[inline]
    fn adt(&self, id: AdtId) -> Option<&Adt> {
        self.adts.get(id)
    }
    fn opaque(&self, id: OpaqueId) -> Option<&Opaque> {
        self.opaques.get(id)
    }
    fn signature(&self, id: FnId) -> Option<&FnItem> {
        self.functions.get(id)
    }
    fn coroutine(&self, id: CoroutineId) -> Option<&Coroutine> {
        self.coroutines.get(id)
    }
    #[inline]
    fn impl_(&self, id: ImplId) -> &Impl {
        self.impl_row(id).expect("an impl that was read")
    }
    fn impls(&self, of: TraitId, head: Option<Head>) -> &Bucket {
        let found = match head {
            Some(head) => self.by_head.get(&(of, head)),
            None => self.blanket.get(of),
        };
        found.unwrap_or(&self.no_impls)
    }
    fn has_special(&self, of: TraitId) -> bool {
        self.special.contains(&of)
    }
    fn lang(&self) -> &Lang {
        &self.lang
    }
    fn crate_of(&self, item: Item) -> CrateId {
        self.items[self.number_of(item).0 as usize].krate
    }
    fn name(&self, item: Item) -> String {
        self.path(self.number_of(item)).to_string()
    }
}

impl World {
    pub fn number_of(&self, item: Item) -> ItemNumber {
        ItemNumber(match item {
            Item::Trait(TraitId(i)) | Item::Assoc(AssocId(i)) | Item::Adt(AdtId(i)) | Item::Foreign(ForeignId(i)) => i,
            Item::Opaque(OpaqueId(i)) | Item::Function(FnId(i)) | Item::Closure(ClosureId(i)) => i,
            Item::AsyncClosure(AsyncClosureId(i)) | Item::Coroutine(CoroutineId(i)) => i,
            Item::Const(ConstId(i)) | Item::Alias(AliasId(i)) => i,
            Item::Impl(id) => return self.impl_item(id),
        })
    }
}
