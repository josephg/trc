//! The table of facts.
use crate::{ids::*, slots::Slots, state::*, Map, World};
use derust_holding::Holds;
use std::{
    hash::BuildHasher,
    sync::{atomic::AtomicBool, Mutex, OnceLock},
};

/// What a fact came to, and how.
pub(crate) struct Made<W: World> {
    pub value: W::Value,
    /// In the order in which it asked.
    pub reads: Box<[Read]>,
    /// It asked for something that waited for it.
    pub saw_ring: bool,
}
impl<W: World> Made<W> {
    /// The facts that this one leads to, as often as it names them.
    pub fn leads_to(&self) -> Vec<FactId> {
        let mut all = vec![];
        self.value.each_held(&mut |held| match held {
            Held::Fact(id) => all.push(id),
            Held::Shared(_) => {}
        });
        all
    }
}
pub(crate) struct Fact<W: World> {
    pub key: W::Key,
    pub state: State,
    /// It has to be made again: something that it read did change, or its own text.
    pub must: AtomicBool,
    /// From an earlier build. While it is there, an edit can tell whether anything came out differently.
    pub old: Option<Box<Made<W>>>,
    /// From this build. Before the first edit all are here, as nobody has had a reason to move them.
    pub new: OnceLock<Box<Made<W>>>,
    /// How many results have read it or lead to it, and one if it is a root. Not counted for what its owner keeps.
    pub uses: u32,
}
impl<W: World> Fact<W> {
    pub fn new(key: W::Key) -> Self {
        Fact {
            key,
            state: State::new(),
            must: AtomicBool::new(false),
            old: None,
            new: OnceLock::new(),
            uses: 0,
        }
    }
    pub fn made(&self) -> Option<&Made<W>> {
        self.new.get().or(self.old.as_ref()).map(|made| &**made)
    }
    pub fn take_made(&mut self) -> Option<Box<Made<W>>> {
        self.new.take().or(self.old.take())
    }
}

const SHARDS_BITS: u32 = 5;
type Shard<W> = Mutex<Map<<W as World>::Key, FactId>>;
pub(crate) struct Table<W: World> {
    slots: Slots<Fact<W>>,
    /// The facts that are found by their key: all but those that their owner keeps.
    by_key: [Shard<W>; 1 << SHARDS_BITS],
}
impl<W: World> Table<W> {
    pub fn new() -> Self {
        Table { slots: Slots::default(), by_key: Default::default() }
    }
    fn shard(key: &W::Key) -> usize {
        (rustc_hash::FxBuildHasher.hash_one(key) >> (64 - SHARDS_BITS)) as usize
    }
    pub fn add(&self, key: W::Key) -> FactId {
        FactId::new(self.slots.add(Fact::new(key)))
    }
    /// The number for a key, and whether it is new.
    pub fn find_or_add(&self, key: &W::Key) -> (FactId, bool) {
        let mut shard = self.by_key[Self::shard(key)].lock().unwrap();
        if let Some(id) = shard.get(key) {
            return (*id, false);
        }
        let id = self.add(key.clone());
        shard.insert(key.clone(), id);
        (id, true)
    }
    pub fn find(&self, key: &W::Key) -> Option<FactId> {
        self.by_key[Self::shard(key)].lock().unwrap().get(key).copied()
    }
    #[inline]
    pub fn get(&self, id: FactId) -> Option<&Fact<W>> {
        self.slots.get(id.number())
    }
    #[inline]
    pub fn get_mut(&mut self, id: FactId) -> Option<&mut Fact<W>> {
        self.slots.get_mut(id.number())
    }
    /// One that must be there.
    pub fn fact(&mut self, id: FactId) -> &mut Fact<W> {
        self.get_mut(id).expect("a fact that is gone")
    }
    pub fn stage(&self, id: FactId) -> Option<Stage> {
        Some(self.get(id)?.state.load())
    }
    /// Removes the fact, which can be found by its key.
    pub fn take_keyed(&mut self, id: FactId) -> Option<Fact<W>> {
        let fact = self.slots.take(id.number())?;
        self.by_key[Self::shard(&fact.key)].get_mut().unwrap().remove(&fact.key);
        Some(fact)
    }
    /// Removes the fact of an owner.
    pub fn take(&mut self, id: FactId) {
        self.slots.take(id.number());
    }
    pub fn iter(&self) -> impl Iterator<Item = (FactId, &Fact<W>)> {
        self.slots.iter().map(|(number, fact)| (FactId::new(number), fact))
    }
    /// For each fact that is there or was. Unlike `iter` it leaves the table free to be changed.
    pub fn hints(&self) -> impl Iterator<Item = FactHint> + use<W> {
        (0..self.slots.end()).map(FactHint)
    }
    /// Whoever has the number now.
    pub fn hinted(&self, hint: FactHint) -> Option<FactId> {
        Some(FactId::new(self.slots.number_at(hint.0)?))
    }
    pub fn len(&self) -> usize {
        self.slots.len()
    }
}
