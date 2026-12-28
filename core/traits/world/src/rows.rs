//! All rows of the world, for who makes another world of them.
use crate::{ItemNumber, World};
use derust_traits::{env::Envs, ids::*, items::*};

impl World {
    pub fn all_traits(&self) -> impl Iterator<Item = (TraitId, &Trait)> {
        self.traits.iter()
    }
    pub fn all_assocs(&self) -> impl Iterator<Item = (AssocId, &Assoc)> {
        self.assocs.iter()
    }
    pub fn all_adts(&self) -> impl Iterator<Item = (AdtId, &Adt)> {
        self.adts.iter()
    }
    pub fn all_opaques(&self) -> impl Iterator<Item = (OpaqueId, &Opaque)> {
        self.opaques.iter()
    }
    pub fn all_functions(&self) -> impl Iterator<Item = (FnId, &FnItem)> {
        self.functions.iter()
    }
    pub fn all_coroutines(&self) -> impl Iterator<Item = (CoroutineId, &Coroutine)> {
        self.coroutines.iter()
    }
    pub fn all_impls(&self) -> impl Iterator<Item = (ImplId, &Impl)> {
        self.impl_ids().map(|id| (id, self.impl_(id)))
    }
    /// The bounds in scope within items.
    pub fn all_bounds(&self) -> impl Iterator<Item = (ItemNumber, &[Scheme])> {
        let envs: &Envs = &self.envs;
        self.item_envs.iter().map(move |(&item, &env)| (item, envs.get(env).clauses()))
    }
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}
