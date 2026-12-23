// `BTreeMap`, `VecDeque` and their like, from library/alloc of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0), by tools/takealloc.py.
pub(crate) mod btree {
    mod append {
        use crate::alloc::AllocatorClone;
        use super::node::{self, Root};
        impl<K, V> Root<K, V> {
            pub(super) fn bulk_push<I, A: AllocatorClone>(&mut self, iter: I, length: &mut usize, alloc: A)
            where
                I: Iterator<Item = (K, V)>,
            {
                let mut cur_node = self.borrow_mut().last_leaf_edge().into_node();
                for (key, value) in iter {
                    if cur_node.len() < node::CAPACITY {
                        cur_node.push(key, value);
                    } else {
                        let mut open_node;
                        let mut test_node = cur_node.forget_type();
                        loop {
                            match test_node.ascend() {
                                Ok(parent) => {
                                    let parent = parent.into_node();
                                    if parent.len() < node::CAPACITY {
                                        open_node = parent;
                                        break;
                                    } else {
                                        test_node = parent.forget_type();
                                    }
                                }
                                Err(_) => {
                                    open_node = self.push_internal_level(alloc.clone());
                                    break;
                                }
                            }
                        }
                        let tree_height = open_node.height() - 1;
                        let mut right_tree = Root::new(alloc.clone());
                        for _ in 0..tree_height {
                            right_tree.push_internal_level(alloc.clone());
                        }
                        open_node.push(key, value, right_tree);
                        cur_node = open_node.forget_type().last_leaf_edge().into_node();
                    }
                    *length += 1;
                }
                self.fix_right_border_of_plentiful();
            }
        }
    }
    mod borrow {
        use crate::marker::PhantomData;
        use crate::ptr::NonNull;
        pub(super) struct DormantMutRef<'a, T> {
            ptr: NonNull<T>,
            _marker: PhantomData<&'a mut T>,
        }
        unsafe impl<'a, T> Sync for DormantMutRef<'a, T> where &'a mut T: Sync {}
        unsafe impl<'a, T> Send for DormantMutRef<'a, T> where &'a mut T: Send {}
        impl<'a, T> DormantMutRef<'a, T> {
            pub(super) fn new(t: &'a mut T) -> (&'a mut T, Self) {
                let ptr = NonNull::from(t);
                let new_ref = unsafe { &mut *ptr.as_ptr() };
                (new_ref, Self { ptr, _marker: PhantomData })
            }
            pub(super) unsafe fn awaken(self) -> &'a mut T {
                unsafe { &mut *self.ptr.as_ptr() }
            }
            pub(super) unsafe fn reborrow(&mut self) -> &'a mut T {
                unsafe { &mut *self.ptr.as_ptr() }
            }
            pub(super) unsafe fn reborrow_shared(&self) -> &'a T {
                unsafe { &*self.ptr.as_ptr() }
            }
        }
    }
    mod dedup_sorted_iter {
        use crate::iter::Peekable;
        pub(super) struct DedupSortedIter<K, V, I>
        where
            I: Iterator<Item = (K, V)>,
        {
            iter: Peekable<I>,
        }
        impl<K, V, I> DedupSortedIter<K, V, I>
        where
            I: Iterator<Item = (K, V)>,
        {
            pub(super) fn new(iter: I) -> Self {
                Self { iter: iter.peekable() }
            }
        }
        impl<K, V, I> Iterator for DedupSortedIter<K, V, I>
        where
            K: Eq,
            I: Iterator<Item = (K, V)>,
        {
            type Item = (K, V);
            fn next(&mut self) -> Option<(K, V)> {
                loop {
                    let next = match self.iter.next() {
                        Some(next) => next,
                        None => return None,
                    };
                    let peeked = match self.iter.peek() {
                        Some(peeked) => peeked,
                        None => return Some(next),
                    };
                    if next.0 != peeked.0 {
                        return Some(next);
                    }
                }
            }
        }
    }
    mod fix {
        use crate::alloc::AllocatorClone;
        use super::map::MIN_LEN;
        use super::node::ForceResult::*;
        use super::node::LeftOrRight::*;
        use super::node::{Handle, NodeRef, Root, marker};
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
            fn fix_node_through_parent<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> Result<Option<NodeRef<marker::Mut<'a>, K, V, marker::Internal>>, Self> {
                let len = self.len();
                if len >= MIN_LEN {
                    Ok(None)
                } else {
                    match self.choose_parent_kv() {
                        Ok(Left(mut left_parent_kv)) => {
                            if left_parent_kv.can_merge() {
                                let parent = left_parent_kv.merge_tracking_parent(alloc);
                                Ok(Some(parent))
                            } else {
                                left_parent_kv.bulk_steal_left(MIN_LEN - len);
                                Ok(None)
                            }
                        }
                        Ok(Right(mut right_parent_kv)) => {
                            if right_parent_kv.can_merge() {
                                let parent = right_parent_kv.merge_tracking_parent(alloc);
                                Ok(Some(parent))
                            } else {
                                right_parent_kv.bulk_steal_right(MIN_LEN - len);
                                Ok(None)
                            }
                        }
                        Err(root) => {
                            if len > 0 {
                                Ok(None)
                            } else {
                                Err(root)
                            }
                        }
                    }
                }
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) fn fix_node_and_affected_ancestors<A: AllocatorClone>(mut self, alloc: A) -> bool {
                loop {
                    match self.fix_node_through_parent(alloc.clone()) {
                        Ok(Some(parent)) => self = parent.forget_type(),
                        Ok(None) => return true,
                        Err(_) => return false,
                    }
                }
            }
        }
        impl<K, V> Root<K, V> {
            pub(super) fn fix_top<A: AllocatorClone>(&mut self, alloc: A) {
                while self.height() > 0 && self.len() == 0 {
                    self.pop_internal_level(alloc.clone());
                }
            }
            pub(super) fn fix_right_border<A: AllocatorClone>(&mut self, alloc: A) {
                self.fix_top(alloc.clone());
                if self.len() > 0 {
                    self.borrow_mut().last_kv().fix_right_border_of_right_edge(alloc.clone());
                    self.fix_top(alloc);
                }
            }
            pub(super) fn fix_left_border<A: AllocatorClone>(&mut self, alloc: A) {
                self.fix_top(alloc.clone());
                if self.len() > 0 {
                    self.borrow_mut().first_kv().fix_left_border_of_left_edge(alloc.clone());
                    self.fix_top(alloc);
                }
            }
            pub(super) fn fix_right_border_of_plentiful(&mut self) {
                let mut cur_node = self.borrow_mut();
                while let Internal(internal) = cur_node.force() {
                    let mut last_kv = internal.last_kv().consider_for_balancing();
                    debug_assert!(last_kv.left_child_len() >= MIN_LEN * 2);
                    let right_child_len = last_kv.right_child_len();
                    if right_child_len < MIN_LEN {
                        last_kv.bulk_steal_left(MIN_LEN - right_child_len);
                    }
                    cur_node = last_kv.into_right_child();
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::KV> {
            fn fix_left_border_of_left_edge<A: AllocatorClone>(mut self, alloc: A) {
                while let Internal(internal_kv) = self.force() {
                    self = internal_kv.fix_left_child(alloc.clone()).first_kv();
                    debug_assert!(self.reborrow().into_node().len() > MIN_LEN);
                }
            }
            fn fix_right_border_of_right_edge<A: AllocatorClone>(mut self, alloc: A) {
                while let Internal(internal_kv) = self.force() {
                    self = internal_kv.fix_right_child(alloc.clone()).last_kv();
                    debug_assert!(self.reborrow().into_node().len() > MIN_LEN);
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
            fn fix_left_child<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
                let mut internal_kv = self.consider_for_balancing();
                let left_len = internal_kv.left_child_len();
                debug_assert!(internal_kv.right_child_len() >= MIN_LEN);
                if internal_kv.can_merge() {
                    internal_kv.merge_tracking_child(alloc)
                } else {
                    let count = (MIN_LEN + 1).saturating_sub(left_len);
                    if count > 0 {
                        internal_kv.bulk_steal_right(count);
                    }
                    internal_kv.into_left_child()
                }
            }
            fn fix_right_child<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
                let mut internal_kv = self.consider_for_balancing();
                let right_len = internal_kv.right_child_len();
                debug_assert!(internal_kv.left_child_len() >= MIN_LEN);
                if internal_kv.can_merge() {
                    internal_kv.merge_tracking_child(alloc)
                } else {
                    let count = (MIN_LEN + 1).saturating_sub(right_len);
                    if count > 0 {
                        internal_kv.bulk_steal_left(count);
                    }
                    internal_kv.into_right_child()
                }
            }
        }
    }
    pub(super) mod map {
        use crate::borrow::Borrow;
        use crate::cmp::Ordering;
        use crate::fmt::{self, Debug};
        use crate::hash::{Hash, Hasher};
        use crate::iter::{FusedIterator, TrustedLen};
        use crate::marker::PhantomData;
        use crate::mem::{self, ManuallyDrop};
        use crate::ops::{Bound, Index, RangeBounds};
        use crate::ptr;
        use super::borrow::DormantMutRef;
        use super::dedup_sorted_iter::DedupSortedIter;
        use super::navigate::{LazyLeafRange, LeafRange};
        use super::node::ForceResult::*;
        use super::node::{self, Handle, NodeRef, Root, marker};
        use super::search::SearchResult::*;
        use super::search::{SearchBound, validate_range};
        use super::set_val::SetValZST;
        use crate::alloc::{AllocatorClone, Global};
        use crate::vec::Vec;
        mod entry {
            use crate::fmt::{self, Debug};
            use crate::marker::PhantomData;
            use crate::mem;
            use Entry::*;
            use super::super::borrow::DormantMutRef;
            use super::super::node::{Handle, NodeRef, marker};
            use super::BTreeMap;
            use crate::alloc::{AllocatorClone, Global};
            pub enum Entry<
                'a,
                K: 'a,
                V: 'a,
            A: AllocatorClone = Global,
            > {
                Vacant(#[stable(feature = "rust1", since = "1.0.0")] VacantEntry<'a, K, V, A>),
                Occupied(#[stable(feature = "rust1", since = "1.0.0")] OccupiedEntry<'a, K, V, A>),
            }
            impl<K: Debug + Ord, V: Debug, A: AllocatorClone> Debug for Entry<'_, K, V, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    match *self {
                        Vacant(ref v) => f.debug_tuple("Entry").field(v).finish(),
                        Occupied(ref o) => f.debug_tuple("Entry").field(o).finish(),
                    }
                }
            }
            pub struct VacantEntry<
                'a,
                K,
                V,
            A: AllocatorClone = Global,
            > {
                pub(super) key: K,
                pub(super) handle: Option<Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>>,
                pub(super) dormant_map: DormantMutRef<'a, BTreeMap<K, V, A>>,
                pub(super) alloc: A,
                pub(super) _marker: PhantomData<&'a mut (K, V)>,
            }
            impl<K: Debug + Ord, V, A: AllocatorClone> Debug for VacantEntry<'_, K, V, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_tuple("VacantEntry").field(self.key()).finish()
                }
            }
            pub struct OccupiedEntry<
                'a,
                K,
                V,
            A: AllocatorClone = Global,
            > {
                pub(super) handle: Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::KV>,
                pub(super) dormant_map: DormantMutRef<'a, BTreeMap<K, V, A>>,
                pub(super) alloc: A,
                pub(super) _marker: PhantomData<&'a mut (K, V)>,
            }
            impl<K: Debug + Ord, V: Debug, A: AllocatorClone> Debug for OccupiedEntry<'_, K, V, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct("OccupiedEntry").field("key", self.key()).field("value", self.get()).finish()
                }
            }
            #[non_exhaustive]
            pub struct OccupiedError<
                'a,
                K: 'a,
                V: 'a,
            A: AllocatorClone = Global,
            > {
                pub entry: OccupiedEntry<'a, K, V, A>,
                pub key: K,
                pub value: V,
            }
            impl<K: Debug + Ord, V: Debug, A: AllocatorClone> Debug for OccupiedError<'_, K, V, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct("OccupiedError")
                        .field("key", self.entry.key())
                        .field("uninserted_key", &self.key)
                        .field("old_value", self.entry.get())
                        .field("new_value", &self.value)
                        .finish()
                }
            }
            impl<'a, K: Ord, V, A: AllocatorClone> Entry<'a, K, V, A> {
                pub fn or_insert(self, default: V) -> &'a mut V {
                    match self {
                        Occupied(entry) => entry.into_mut(),
                        Vacant(entry) => entry.insert(default),
                    }
                }
                pub fn or_insert_with<F: FnOnce() -> V>(self, default: F) -> &'a mut V {
                    self.or_try_insert_with(|| Result::<_, !>::Ok(default())).unwrap()
                }
                #[inline]
                pub fn or_try_insert_with<F: FnOnce() -> Result<V, E>, E>(
                    self,
                    default: F,
                ) -> Result<&'a mut V, E> {
                    match self {
                        Occupied(entry) => Ok(entry.into_mut()),
                        Vacant(entry) => Ok(entry.insert(default()?)),
                    }
                }
                #[inline]
                pub fn or_insert_with_key<F: FnOnce(&K) -> V>(self, default: F) -> &'a mut V {
                    self.or_try_insert_with_key(|k| Result::<_, !>::Ok(default(k))).into_ok()
                }
                #[inline]
                pub fn or_try_insert_with_key<F: FnOnce(&K) -> Result<V, E>, E>(
                    self,
                    default: F,
                ) -> Result<&'a mut V, E> {
                    match self {
                        Occupied(entry) => Ok(entry.into_mut()),
                        Vacant(entry) => {
                            let value = default(entry.key())?;
                            Ok(entry.insert(value))
                        }
                    }
                }
                pub fn key(&self) -> &K {
                    match *self {
                        Occupied(ref entry) => entry.key(),
                        Vacant(ref entry) => entry.key(),
                    }
                }
                pub fn and_modify<F>(self, f: F) -> Self
                where
                    F: FnOnce(&mut V),
                {
                    match self {
                        Occupied(mut entry) => {
                            f(entry.get_mut());
                            Occupied(entry)
                        }
                        Vacant(entry) => Vacant(entry),
                    }
                }
                #[inline]
                pub fn insert_entry(self, value: V) -> OccupiedEntry<'a, K, V, A> {
                    match self {
                        Occupied(mut entry) => {
                            entry.insert(value);
                            entry
                        }
                        Vacant(entry) => entry.insert_entry(value),
                    }
                }
            }
            impl<'a, K: Ord, V: Default, A: AllocatorClone> Entry<'a, K, V, A> {
                pub fn or_default(self) -> &'a mut V {
                    match self {
                        Occupied(entry) => entry.into_mut(),
                        Vacant(entry) => entry.insert(Default::default()),
                    }
                }
            }
            impl<'a, K: Ord, V, A: AllocatorClone> VacantEntry<'a, K, V, A> {
                pub fn key(&self) -> &K {
                    &self.key
                }
                pub fn into_key(self) -> K {
                    self.key
                }
                pub fn insert(self, value: V) -> &'a mut V {
                    self.insert_entry(value).into_mut()
                }
                pub fn insert_entry(mut self, value: V) -> OccupiedEntry<'a, K, V, A> {
                    let handle = match self.handle {
                        None => {
                            let map = unsafe { self.dormant_map.reborrow() };
                            let root = map.root.insert(NodeRef::new_leaf(self.alloc.clone()).forget_type());
                            unsafe {
                                let mut leaf = root.borrow_mut().cast_to_leaf_unchecked();
                                leaf.push_with_handle(self.key, value)
                            }
                        }
                        Some(handle) => handle.insert_recursing(self.key, value, self.alloc.clone(), |ins| {
                            drop(ins.left);
                            let map = unsafe { self.dormant_map.reborrow() };
                            let root = map.root.as_mut().unwrap();
                            root.push_internal_level(self.alloc.clone()).push(ins.kv.0, ins.kv.1, ins.right)
                        }),
                    };
                    unsafe { self.dormant_map.reborrow().length += 1 };
                    OccupiedEntry {
                        handle: handle.forget_node_type(),
                        dormant_map: self.dormant_map,
                        alloc: self.alloc,
                        _marker: PhantomData,
                    }
                }
            }
            impl<'a, K: Ord, V, A: AllocatorClone> OccupiedEntry<'a, K, V, A> {
                pub fn key(&self) -> &K {
                    self.handle.reborrow().into_kv().0
                }
                pub(crate) fn into_key(self) -> &'a K {
                    self.handle.into_kv_mut().0
                }
                pub fn remove_entry(self) -> (K, V) {
                    self.remove_kv()
                }
                pub fn get(&self) -> &V {
                    self.handle.reborrow().into_kv().1
                }
                pub fn get_mut(&mut self) -> &mut V {
                    self.handle.kv_mut().1
                }
                pub fn into_mut(self) -> &'a mut V {
                    self.handle.into_val_mut()
                }
                pub fn insert(&mut self, value: V) -> V {
                    mem::replace(self.get_mut(), value)
                }
                pub fn remove(self) -> V {
                    self.remove_kv().1
                }
                pub(super) fn remove_kv(self) -> (K, V) {
                    let mut emptied_internal_root = false;
                    let (old_kv, _) =
                        self.handle.remove_kv_tracking(|| emptied_internal_root = true, self.alloc.clone());
                    let map = unsafe { self.dormant_map.awaken() };
                    map.length -= 1;
                    if emptied_internal_root {
                        let root = map.root.as_mut().unwrap();
                        root.pop_internal_level(self.alloc);
                    }
                    old_kv
                }
            }
        }
        use Entry::*;
        pub use entry::{Entry, OccupiedEntry, OccupiedError, VacantEntry};
        pub(super) const MIN_LEN: usize = node::MIN_LEN_AFTER_SPLIT;
        pub struct BTreeMap<
            K,
            V,
        A: AllocatorClone = Global,
        > {
            root: Option<Root<K, V>>,
            length: usize,
            pub(super) alloc: ManuallyDrop<A>,
            _marker: PhantomData<crate::boxed::Box<(K, V), A>>,
        }
        impl<K, V, A: AllocatorClone> Drop for BTreeMap<K, V, A> {
            fn drop(&mut self) {
                if let Some(root) = self.root.take() {
                    unsafe { root.into_dying().drop_tree(ManuallyDrop::take(&mut self.alloc)) };
                } else {
                    unsafe { ManuallyDrop::drop(&mut self.alloc) };
                }
            }
        }
        impl<K: Clone, V: Clone, A: AllocatorClone> Clone for BTreeMap<K, V, A> {
            fn clone(&self) -> BTreeMap<K, V, A> {
                fn clone_subtree<'a, K: Clone, V: Clone, A: AllocatorClone>(
                    node: NodeRef<marker::Immut<'a>, K, V, marker::LeafOrInternal>,
                    alloc: A,
                ) -> BTreeMap<K, V, A>
                where
                    K: 'a,
                    V: 'a,
                {
                    match node.force() {
                        Leaf(leaf) => {
                            let mut out_tree = BTreeMap {
                                root: Some(Root::new(alloc.clone())),
                                length: 0,
                                alloc: ManuallyDrop::new(alloc),
                                _marker: PhantomData,
                            };
                            {
                                let root = out_tree.root.as_mut().unwrap();
                                let mut out_node = match root.borrow_mut().force() {
                                    Leaf(leaf) => leaf,
                                    Internal(_) => unreachable!(),
                                };
                                let mut in_edge = leaf.first_edge();
                                while let Ok(kv) = in_edge.right_kv() {
                                    let (k, v) = kv.into_kv();
                                    in_edge = kv.right_edge();
                                    out_node.push(k.clone(), v.clone());
                                    out_tree.length += 1;
                                }
                            }
                            out_tree
                        }
                        Internal(internal) => {
                            let mut out_tree =
                                clone_subtree(internal.first_edge().descend(), alloc.clone());
                            {
                                let out_root = out_tree.root.as_mut().unwrap();
                                let mut out_node = out_root.push_internal_level(alloc.clone());
                                let mut in_edge = internal.first_edge();
                                while let Ok(kv) = in_edge.right_kv() {
                                    let (k, v) = kv.into_kv();
                                    in_edge = kv.right_edge();
                                    let k = (*k).clone();
                                    let v = (*v).clone();
                                    let subtree = clone_subtree(in_edge.descend(), alloc.clone());
                                    let (subroot, sublength) = {
                                        let mut subtree = ManuallyDrop::new(subtree);
                                        let root = unsafe { ptr::read(&subtree.root) };
                                        let length = subtree.length;
                                        unsafe { ManuallyDrop::drop(&mut subtree.alloc) }
                                        (root, length)
                                    };
                                    out_node.push(
                                        k,
                                        v,
                                        subroot.unwrap_or_else(|| Root::new(alloc.clone())),
                                    );
                                    out_tree.length += 1 + sublength;
                                }
                            }
                            out_tree
                        }
                    }
                }
                if self.is_empty() {
                    BTreeMap::new_in((*self.alloc).clone())
                } else {
                    clone_subtree(self.root.as_ref().unwrap().reborrow(), (*self.alloc).clone())
                }
            }
        }
        impl<K, A: AllocatorClone> BTreeMap<K, SetValZST, A> {
            pub(super) fn replace(&mut self, key: K) -> Option<K>
            where
                K: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let root_node =
                    map.root.get_or_insert_with(|| Root::new((*map.alloc).clone())).borrow_mut();
                match root_node.search_tree::<K>(&key) {
                    Found(mut kv) => Some(mem::replace(kv.key_mut(), key)),
                    GoDown(handle) => {
                        VacantEntry {
                            key,
                            handle: Some(handle),
                            dormant_map,
                            alloc: (*map.alloc).clone(),
                            _marker: PhantomData,
                        }
                        .insert(SetValZST);
                        None
                    }
                }
            }
            pub(super) fn get_or_insert_with<Q: ?Sized, F>(&mut self, q: &Q, f: F) -> &K
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
                F: FnOnce(&Q) -> K,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let root_node =
                    map.root.get_or_insert_with(|| Root::new((*map.alloc).clone())).borrow_mut();
                match root_node.search_tree(q) {
                    Found(handle) => handle.into_kv_mut().0,
                    GoDown(handle) => {
                        let key = f(q);
                        assert!(*key.borrow() == *q, "new value is not equal");
                        VacantEntry {
                            key,
                            handle: Some(handle),
                            dormant_map,
                            alloc: (*map.alloc).clone(),
                            _marker: PhantomData,
                        }
                        .insert_entry(SetValZST)
                        .into_key()
                    }
                }
            }
        }
        pub struct Iter<'a, K: 'a, V: 'a> {
            range: LazyLeafRange<marker::Immut<'a>, K, V>,
            length: usize,
        }
        impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Iter<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.clone()).finish()
            }
        }
        impl<'a, K: 'a, V: 'a> Default for Iter<'a, K, V> {
            fn default() -> Self {
                Iter { range: Default::default(), length: 0 }
            }
        }
        pub struct IterMut<'a, K: 'a, V: 'a> {
            range: LazyLeafRange<marker::ValMut<'a>, K, V>,
            length: usize,
            _marker: PhantomData<&'a mut (K, V)>,
        }
        impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IterMut<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let range = Iter { range: self.range.reborrow(), length: self.length };
                f.debug_list().entries(range).finish()
            }
        }
        impl<'a, K: 'a, V: 'a> Default for IterMut<'a, K, V> {
            fn default() -> Self {
                IterMut { range: Default::default(), length: 0, _marker: PhantomData {} }
            }
        }
        pub struct IntoIter<
            K,
            V,
        A: AllocatorClone = Global,
        > {
            range: LazyLeafRange<marker::Dying, K, V>,
            length: usize,
            alloc: A,
        }
        impl<K, V, A: AllocatorClone> IntoIter<K, V, A> {
            #[inline]
            pub(super) fn iter(&self) -> Iter<'_, K, V> {
                Iter { range: self.range.reborrow(), length: self.length }
            }
        }
        impl<K: Debug, V: Debug, A: AllocatorClone> Debug for IntoIter<K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.iter()).finish()
            }
        }
        impl<K, V, A> Default for IntoIter<K, V, A>
        where
            A: AllocatorClone + Default,
        {
            fn default() -> Self {
                IntoIter { range: Default::default(), length: 0, alloc: Default::default() }
            }
        }
        pub struct Keys<'a, K, V> {
            inner: Iter<'a, K, V>,
        }
        impl<K: fmt::Debug, V> fmt::Debug for Keys<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.clone()).finish()
            }
        }
        pub struct Values<'a, K, V> {
            inner: Iter<'a, K, V>,
        }
        impl<K, V: fmt::Debug> fmt::Debug for Values<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.clone()).finish()
            }
        }
        pub struct ValuesMut<'a, K, V> {
            inner: IterMut<'a, K, V>,
        }
        impl<K, V: fmt::Debug> fmt::Debug for ValuesMut<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.inner.iter().map(|(_, val)| val)).finish()
            }
        }
        pub struct IntoKeys<
            K,
            V,
        A: AllocatorClone = Global,
        > {
            inner: IntoIter<K, V, A>,
        }
        impl<K: fmt::Debug, V, A: AllocatorClone> fmt::Debug for IntoKeys<K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.inner.iter().map(|(key, _)| key)).finish()
            }
        }
        pub struct IntoValues<
            K,
            V,
        A: AllocatorClone = Global,
        > {
            inner: IntoIter<K, V, A>,
        }
        impl<K, V: fmt::Debug, A: AllocatorClone> fmt::Debug for IntoValues<K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.inner.iter().map(|(_, val)| val)).finish()
            }
        }
        pub struct Range<'a, K: 'a, V: 'a> {
            inner: LeafRange<marker::Immut<'a>, K, V>,
        }
        impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for Range<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.clone()).finish()
            }
        }
        pub struct RangeMut<'a, K: 'a, V: 'a> {
            inner: LeafRange<marker::ValMut<'a>, K, V>,
            _marker: PhantomData<&'a mut (K, V)>,
        }
        impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for RangeMut<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let range = Range { inner: self.inner.reborrow() };
                f.debug_list().entries(range).finish()
            }
        }
        impl<K, V> BTreeMap<K, V> {
            #[inline]
            pub const fn new() -> BTreeMap<K, V> {
                BTreeMap { root: None, length: 0, alloc: ManuallyDrop::new(Global), _marker: PhantomData }
            }
        }
        impl<K, V, A: AllocatorClone> BTreeMap<K, V, A> {
            pub fn clear(&mut self) {
                drop(BTreeMap {
                    root: self.root.take(),
                    length: mem::replace(&mut self.length, 0),
                    alloc: self.alloc.clone(),
                    _marker: PhantomData,
                });
            }
            pub const fn new_in(alloc: A) -> BTreeMap<K, V, A> {
                BTreeMap { root: None, length: 0, alloc: ManuallyDrop::new(alloc), _marker: PhantomData }
            }
            #[inline]
            pub fn allocator(&self) -> &A {
                &self.alloc
            }
        }
        impl<K, V, A: AllocatorClone> BTreeMap<K, V, A> {
            pub fn get<Q: ?Sized>(&self, key: &Q) -> Option<&V>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let root_node = self.root.as_ref()?.reborrow();
                match root_node.search_tree(key) {
                    Found(handle) => Some(handle.into_kv().1),
                    GoDown(_) => None,
                }
            }
            pub fn get_key_value<Q: ?Sized>(&self, k: &Q) -> Option<(&K, &V)>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let root_node = self.root.as_ref()?.reborrow();
                match root_node.search_tree(k) {
                    Found(handle) => Some(handle.into_kv()),
                    GoDown(_) => None,
                }
            }
            pub fn first_key_value(&self) -> Option<(&K, &V)>
            where
                K: Ord,
            {
                let root_node = self.root.as_ref()?.reborrow();
                root_node.first_leaf_edge().right_kv().ok().map(Handle::into_kv)
            }
            pub fn first_entry(&mut self) -> Option<OccupiedEntry<'_, K, V, A>>
            where
                K: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let root_node = map.root.as_mut()?.borrow_mut();
                let kv = root_node.first_leaf_edge().right_kv().ok()?;
                Some(OccupiedEntry {
                    handle: kv.forget_node_type(),
                    dormant_map,
                    alloc: (*map.alloc).clone(),
                    _marker: PhantomData,
                })
            }
            pub fn pop_first(&mut self) -> Option<(K, V)>
            where
                K: Ord,
            {
                self.first_entry().map(|entry| entry.remove_entry())
            }
            pub fn last_key_value(&self) -> Option<(&K, &V)>
            where
                K: Ord,
            {
                let root_node = self.root.as_ref()?.reborrow();
                root_node.last_leaf_edge().left_kv().ok().map(Handle::into_kv)
            }
            pub fn last_entry(&mut self) -> Option<OccupiedEntry<'_, K, V, A>>
            where
                K: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let root_node = map.root.as_mut()?.borrow_mut();
                let kv = root_node.last_leaf_edge().left_kv().ok()?;
                Some(OccupiedEntry {
                    handle: kv.forget_node_type(),
                    dormant_map,
                    alloc: (*map.alloc).clone(),
                    _marker: PhantomData,
                })
            }
            pub fn pop_last(&mut self) -> Option<(K, V)>
            where
                K: Ord,
            {
                self.last_entry().map(|entry| entry.remove_entry())
            }
            pub fn contains_key<Q: ?Sized>(&self, key: &Q) -> bool
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.get(key).is_some()
            }
            pub fn get_mut<Q: ?Sized>(&mut self, key: &Q) -> Option<&mut V>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let root_node = self.root.as_mut()?.borrow_mut();
                match root_node.search_tree(key) {
                    Found(handle) => Some(handle.into_val_mut()),
                    GoDown(_) => None,
                }
            }
            pub fn insert(&mut self, key: K, value: V) -> Option<V>
            where
                K: Ord,
            {
                match self.entry(key) {
                    Occupied(mut entry) => Some(entry.insert(value)),
                    Vacant(entry) => {
                        entry.insert(value);
                        None
                    }
                }
            }
            pub fn try_insert(&mut self, key: K, value: V) -> Result<&mut V, OccupiedError<'_, K, V, A>>
            where
                K: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let handle = match map.root {
                    Some(ref mut root) => match root.borrow_mut().search_tree(&key) {
                        Found(handle) => {
                            let entry = OccupiedEntry {
                                handle,
                                dormant_map,
                                alloc: (*map.alloc).clone(),
                                _marker: PhantomData,
                            };
                            return Err(OccupiedError { entry, key, value });
                        }
                        GoDown(handle) => Some(handle),
                    },
                    None => None,
                };
                let entry = VacantEntry {
                    key,
                    handle,
                    dormant_map,
                    alloc: (*map.alloc).clone(),
                    _marker: PhantomData,
                };
                Ok(entry.insert(value))
            }
            pub fn remove<Q: ?Sized>(&mut self, key: &Q) -> Option<V>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.remove_entry(key).map(|(_, v)| v)
            }
            pub fn remove_entry<Q: ?Sized>(&mut self, key: &Q) -> Option<(K, V)>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                let root_node = map.root.as_mut()?.borrow_mut();
                match root_node.search_tree(key) {
                    Found(handle) => Some(
                        OccupiedEntry {
                            handle,
                            dormant_map,
                            alloc: (*map.alloc).clone(),
                            _marker: PhantomData,
                        }
                        .remove_entry(),
                    ),
                    GoDown(_) => None,
                }
            }
            #[inline]
            pub fn retain<F>(&mut self, mut f: F)
            where
                K: Ord,
                F: FnMut(&K, &mut V) -> bool,
            {
                self.extract_if(.., |k, v| !f(k, v)).for_each(drop);
            }
            pub fn append(&mut self, other: &mut Self)
            where
                K: Ord,
                A: Clone,
            {
                let other = mem::replace(other, Self::new_in((*self.alloc).clone()));
                self.merge(other, |_key, _self_val, other_val| other_val);
            }
            pub fn merge(&mut self, mut other: Self, mut conflict: impl FnMut(&K, V, V) -> V)
            where
                K: Ord,
                A: Clone,
            {
                if other.is_empty() {
                    return;
                }
                if self.is_empty() {
                    mem::swap(self, &mut other);
                    return;
                }
                let mut other_iter = other.into_iter();
                let (first_other_key, first_other_val) = other_iter.next().unwrap();
                let mut self_cursor = self.lower_bound_mut(Bound::Included(&first_other_key));
                if let Some((self_key, _)) = self_cursor.peek_next() {
                    match K::cmp(self_key, &first_other_key) {
                        Ordering::Equal => {
                            if let Some((k, v)) = self_cursor.remove_next() {
                                let v = conflict(&k, v, first_other_val);
                                unsafe { self_cursor.insert_after_unchecked(k, v) };
                            }
                        }
                        Ordering::Greater =>
                        unsafe {
                            self_cursor.insert_before_unchecked(first_other_key, first_other_val);
                        },
                        Ordering::Less => {
                            unreachable!("Cursor's peek_next should return None.");
                        }
                    }
                } else {
                    unsafe {
                        self_cursor.insert_before_unchecked(first_other_key, first_other_val);
                    }
                }
                for (other_key, other_val) in other_iter {
                    loop {
                        if let Some((self_key, _)) = self_cursor.peek_next() {
                            match K::cmp(self_key, &other_key) {
                                Ordering::Equal => {
                                    if let Some((k, v)) = self_cursor.remove_next() {
                                        let v = conflict(&k, v, other_val);
                                        unsafe { self_cursor.insert_after_unchecked(k, v) };
                                    }
                                    break;
                                }
                                Ordering::Greater => {
                                    unsafe {
                                        self_cursor.insert_before_unchecked(other_key, other_val);
                                    }
                                    break;
                                }
                                Ordering::Less => {
                                    self_cursor.next();
                                }
                            }
                        } else {
                            unsafe {
                                self_cursor.insert_before_unchecked(other_key, other_val);
                            }
                            break;
                        }
                    }
                }
            }
            pub fn range<T: ?Sized, R>(&self, range: R) -> Range<'_, K, V>
            where
                T: Ord,
                K: Borrow<T> + Ord,
                R: RangeBounds<T>,
            {
                if let Some(root) = &self.root {
                    Range { inner: root.reborrow().range_search(range) }
                } else {
                    validate_range::<T, V>(&range);
                    Range { inner: LeafRange::none() }
                }
            }
            pub fn range_mut<T: ?Sized, R>(&mut self, range: R) -> RangeMut<'_, K, V>
            where
                T: Ord,
                K: Borrow<T> + Ord,
                R: RangeBounds<T>,
            {
                if let Some(root) = &mut self.root {
                    RangeMut { inner: root.borrow_valmut().range_search(range), _marker: PhantomData }
                } else {
                    validate_range::<T, V>(&range);
                    RangeMut { inner: LeafRange::none(), _marker: PhantomData }
                }
            }
            pub fn entry(&mut self, key: K) -> Entry<'_, K, V, A>
            where
                K: Ord,
            {
                let (map, dormant_map) = DormantMutRef::new(self);
                match map.root {
                    None => Vacant(VacantEntry {
                        key,
                        handle: None,
                        dormant_map,
                        alloc: (*map.alloc).clone(),
                        _marker: PhantomData,
                    }),
                    Some(ref mut root) => match root.borrow_mut().search_tree(&key) {
                        Found(handle) => Occupied(OccupiedEntry {
                            handle,
                            dormant_map,
                            alloc: (*map.alloc).clone(),
                            _marker: PhantomData,
                        }),
                        GoDown(handle) => Vacant(VacantEntry {
                            key,
                            handle: Some(handle),
                            dormant_map,
                            alloc: (*map.alloc).clone(),
                            _marker: PhantomData,
                        }),
                    },
                }
            }
            pub fn split_off<Q: ?Sized + Ord>(&mut self, key: &Q) -> Self
            where
                K: Borrow<Q> + Ord,
                A: Clone,
            {
                if self.is_empty() {
                    return Self::new_in((*self.alloc).clone());
                }
                let total_num = self.len();
                let left_root = self.root.as_mut().unwrap();
                let right_root = left_root.split_off(key, (*self.alloc).clone());
                let (new_left_len, right_len) = Root::calc_split_length(total_num, left_root, &right_root);
                self.length = new_left_len;
                BTreeMap {
                    root: Some(right_root),
                    length: right_len,
                    alloc: self.alloc.clone(),
                    _marker: PhantomData,
                }
            }
            pub fn extract_if<F, R>(&mut self, range: R, pred: F) -> ExtractIf<'_, K, V, R, F, A>
            where
                K: Ord,
                R: RangeBounds<K>,
                F: FnMut(&K, &mut V) -> bool,
            {
                let (inner, alloc) = self.extract_if_inner(range);
                ExtractIf { pred, inner, alloc }
            }
            pub(super) fn extract_if_inner<R>(&mut self, range: R) -> (ExtractIfInner<'_, K, V, R>, A)
            where
                K: Ord,
                R: RangeBounds<K>,
            {
                if let Some(root) = self.root.as_mut() {
                    let (root, dormant_root) = DormantMutRef::new(root);
                    let first = root.borrow_mut().lower_bound(SearchBound::from_range(range.start_bound()));
                    (
                        ExtractIfInner {
                            length: &mut self.length,
                            dormant_root: Some(dormant_root),
                            cur_leaf_edge: Some(first),
                            range,
                        },
                        (*self.alloc).clone(),
                    )
                } else {
                    (
                        ExtractIfInner {
                            length: &mut self.length,
                            dormant_root: None,
                            cur_leaf_edge: None,
                            range,
                        },
                        (*self.alloc).clone(),
                    )
                }
            }
            #[inline]
            pub fn into_keys(self) -> IntoKeys<K, V, A> {
                IntoKeys { inner: self.into_iter() }
            }
            #[inline]
            pub fn into_values(self) -> IntoValues<K, V, A> {
                IntoValues { inner: self.into_iter() }
            }
            pub(crate) fn bulk_build_from_sorted_iter<I>(iter: I, alloc: A) -> Self
            where
                K: Ord,
                I: IntoIterator<Item = (K, V)>,
            {
                let mut root = Root::new(alloc.clone());
                let mut length = 0;
                root.bulk_push(DedupSortedIter::new(iter.into_iter()), &mut length, alloc.clone());
                BTreeMap { root: Some(root), length, alloc: ManuallyDrop::new(alloc), _marker: PhantomData }
            }
        }
        impl<'a, K, V, A: AllocatorClone> IntoIterator for &'a BTreeMap<K, V, A> {
            type Item = (&'a K, &'a V);
            type IntoIter = Iter<'a, K, V>;
            fn into_iter(self) -> Iter<'a, K, V> {
                self.iter()
            }
        }
        impl<'a, K: 'a, V: 'a> Iterator for Iter<'a, K, V> {
            type Item = (&'a K, &'a V);
            fn next(&mut self) -> Option<(&'a K, &'a V)> {
                if self.length == 0 {
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.next_unchecked() })
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.length, Some(self.length))
            }
            fn last(mut self) -> Option<(&'a K, &'a V)> {
                self.next_back()
            }
            fn min(mut self) -> Option<(&'a K, &'a V)>
            where
                (&'a K, &'a V): Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<(&'a K, &'a V)>
            where
                (&'a K, &'a V): Ord,
            {
                self.next_back()
            }
        }
        impl<K, V> FusedIterator for Iter<'_, K, V> {}
        impl<'a, K: 'a, V: 'a> DoubleEndedIterator for Iter<'a, K, V> {
            fn next_back(&mut self) -> Option<(&'a K, &'a V)> {
                if self.length == 0 {
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.next_back_unchecked() })
                }
            }
        }
        impl<K, V> ExactSizeIterator for Iter<'_, K, V> {
            fn len(&self) -> usize {
                self.length
            }
        }
        unsafe impl<K, V> TrustedLen for Iter<'_, K, V> {}
        impl<K, V> Clone for Iter<'_, K, V> {
            fn clone(&self) -> Self {
                Iter { range: self.range.clone(), length: self.length }
            }
        }
        impl<'a, K, V, A: AllocatorClone> IntoIterator for &'a mut BTreeMap<K, V, A> {
            type Item = (&'a K, &'a mut V);
            type IntoIter = IterMut<'a, K, V>;
            fn into_iter(self) -> IterMut<'a, K, V> {
                self.iter_mut()
            }
        }
        impl<'a, K, V> Iterator for IterMut<'a, K, V> {
            type Item = (&'a K, &'a mut V);
            fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
                if self.length == 0 {
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.next_unchecked() })
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.length, Some(self.length))
            }
            fn last(mut self) -> Option<(&'a K, &'a mut V)> {
                self.next_back()
            }
            fn min(mut self) -> Option<(&'a K, &'a mut V)>
            where
                (&'a K, &'a mut V): Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<(&'a K, &'a mut V)>
            where
                (&'a K, &'a mut V): Ord,
            {
                self.next_back()
            }
        }
        impl<'a, K, V> DoubleEndedIterator for IterMut<'a, K, V> {
            fn next_back(&mut self) -> Option<(&'a K, &'a mut V)> {
                if self.length == 0 {
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.next_back_unchecked() })
                }
            }
        }
        impl<K, V> ExactSizeIterator for IterMut<'_, K, V> {
            fn len(&self) -> usize {
                self.length
            }
        }
        unsafe impl<K, V> TrustedLen for IterMut<'_, K, V> {}
        impl<K, V> FusedIterator for IterMut<'_, K, V> {}
        impl<'a, K, V> IterMut<'a, K, V> {
            #[inline]
            pub(super) fn iter(&self) -> Iter<'_, K, V> {
                Iter { range: self.range.reborrow(), length: self.length }
            }
        }
        impl<K, V, A: AllocatorClone> IntoIterator for BTreeMap<K, V, A> {
            type Item = (K, V);
            type IntoIter = IntoIter<K, V, A>;
            fn into_iter(self) -> IntoIter<K, V, A> {
                let mut me = ManuallyDrop::new(self);
                if let Some(root) = me.root.take() {
                    let full_range = root.into_dying().full_range();
                    IntoIter {
                        range: full_range,
                        length: me.length,
                        alloc: unsafe { ManuallyDrop::take(&mut me.alloc) },
                    }
                } else {
                    IntoIter {
                        range: LazyLeafRange::none(),
                        length: 0,
                        alloc: unsafe { ManuallyDrop::take(&mut me.alloc) },
                    }
                }
            }
        }
        impl<K, V, A: AllocatorClone> Drop for IntoIter<K, V, A> {
            fn drop(&mut self) {
                struct DropGuard<'a, K, V, A: AllocatorClone>(&'a mut IntoIter<K, V, A>);
                impl<'a, K, V, A: AllocatorClone> Drop for DropGuard<'a, K, V, A> {
                    fn drop(&mut self) {
                        while let Some(kv) = self.0.dying_next() {
                            unsafe { kv.drop_key_val() };
                        }
                    }
                }
                while let Some(kv) = self.dying_next() {
                    let guard = DropGuard(self);
                    unsafe { kv.drop_key_val() };
                    mem::forget(guard);
                }
            }
        }
        impl<K, V, A: AllocatorClone> IntoIter<K, V, A> {
            fn dying_next(
                &mut self,
            ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>> {
                if self.length == 0 {
                    self.range.deallocating_end(self.alloc.clone());
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.deallocating_next_unchecked(self.alloc.clone()) })
                }
            }
            fn dying_next_back(
                &mut self,
            ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>> {
                if self.length == 0 {
                    self.range.deallocating_end(self.alloc.clone());
                    None
                } else {
                    self.length -= 1;
                    Some(unsafe { self.range.deallocating_next_back_unchecked(self.alloc.clone()) })
                }
            }
        }
        impl<K, V, A: AllocatorClone> Iterator for IntoIter<K, V, A> {
            type Item = (K, V);
            fn next(&mut self) -> Option<(K, V)> {
                self.dying_next().map(unsafe { |kv| kv.into_key_val() })
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.length, Some(self.length))
            }
        }
        impl<K, V, A: AllocatorClone> DoubleEndedIterator for IntoIter<K, V, A> {
            fn next_back(&mut self) -> Option<(K, V)> {
                self.dying_next_back().map(unsafe { |kv| kv.into_key_val() })
            }
        }
        impl<K, V, A: AllocatorClone> ExactSizeIterator for IntoIter<K, V, A> {
            fn len(&self) -> usize {
                self.length
            }
        }
        unsafe impl<K, V, A: AllocatorClone> TrustedLen for IntoIter<K, V, A> {}
        impl<K, V, A: AllocatorClone> FusedIterator for IntoIter<K, V, A> {}
        impl<'a, K, V> Iterator for Keys<'a, K, V> {
            type Item = &'a K;
            fn next(&mut self) -> Option<&'a K> {
                self.inner.next().map(|(k, _)| k)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
            fn last(mut self) -> Option<&'a K> {
                self.next_back()
            }
            fn min(mut self) -> Option<&'a K>
            where
                &'a K: Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<&'a K>
            where
                &'a K: Ord,
            {
                self.next_back()
            }
        }
        impl<'a, K, V> DoubleEndedIterator for Keys<'a, K, V> {
            fn next_back(&mut self) -> Option<&'a K> {
                self.inner.next_back().map(|(k, _)| k)
            }
        }
        impl<K, V> ExactSizeIterator for Keys<'_, K, V> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        unsafe impl<K, V> TrustedLen for Keys<'_, K, V> {}
        impl<K, V> FusedIterator for Keys<'_, K, V> {}
        impl<K, V> Clone for Keys<'_, K, V> {
            fn clone(&self) -> Self {
                Keys { inner: self.inner.clone() }
            }
        }
        impl<K, V> Default for Keys<'_, K, V> {
            fn default() -> Self {
                Keys { inner: Default::default() }
            }
        }
        impl<'a, K, V> Iterator for Values<'a, K, V> {
            type Item = &'a V;
            fn next(&mut self) -> Option<&'a V> {
                self.inner.next().map(|(_, v)| v)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
            fn last(mut self) -> Option<&'a V> {
                self.next_back()
            }
        }
        impl<'a, K, V> DoubleEndedIterator for Values<'a, K, V> {
            fn next_back(&mut self) -> Option<&'a V> {
                self.inner.next_back().map(|(_, v)| v)
            }
        }
        impl<K, V> ExactSizeIterator for Values<'_, K, V> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        unsafe impl<K, V> TrustedLen for Values<'_, K, V> {}
        impl<K, V> FusedIterator for Values<'_, K, V> {}
        impl<K, V> Clone for Values<'_, K, V> {
            fn clone(&self) -> Self {
                Values { inner: self.inner.clone() }
            }
        }
        impl<K, V> Default for Values<'_, K, V> {
            fn default() -> Self {
                Values { inner: Default::default() }
            }
        }
        pub struct ExtractIf<
            'a,
            K,
            V,
            R,
            F,
        A: AllocatorClone = Global,
        > {
            pred: F,
            inner: ExtractIfInner<'a, K, V, R>,
            alloc: A,
        }
        pub(super) struct ExtractIfInner<'a, K, V, R> {
            length: &'a mut usize,
            dormant_root: Option<DormantMutRef<'a, Root<K, V>>>,
            cur_leaf_edge: Option<Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>>,
            range: R,
        }
        impl<K, V, R, F, A> fmt::Debug for ExtractIf<'_, K, V, R, F, A>
        where
            K: fmt::Debug,
            V: fmt::Debug,
            A: AllocatorClone,
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct("ExtractIf").field("peek", &self.inner.peek()).finish_non_exhaustive()
            }
        }
        impl<K, V, R, F, A: AllocatorClone> Iterator for ExtractIf<'_, K, V, R, F, A>
        where
            K: PartialOrd,
            R: RangeBounds<K>,
            F: FnMut(&K, &mut V) -> bool,
        {
            type Item = (K, V);
            fn next(&mut self) -> Option<(K, V)> {
                self.inner.next(&mut self.pred, self.alloc.clone())
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<'a, K, V, R> ExtractIfInner<'a, K, V, R> {
            pub(super) fn peek(&self) -> Option<(&K, &V)> {
                let edge = self.cur_leaf_edge.as_ref()?;
                edge.reborrow().next_kv().ok().map(Handle::into_kv)
            }
            pub(super) fn next<F, A: AllocatorClone>(&mut self, pred: &mut F, alloc: A) -> Option<(K, V)>
            where
                K: PartialOrd,
                R: RangeBounds<K>,
                F: FnMut(&K, &mut V) -> bool,
            {
                while let Ok(mut kv) = self.cur_leaf_edge.take()?.next_kv() {
                    let (k, v) = kv.kv_mut();
                    match self.range.end_bound() {
                        Bound::Included(end) if (*k).le(end) => (),
                        Bound::Excluded(end) if (*k).lt(end) => (),
                        Bound::Unbounded => (),
                        _ => return None,
                    }
                    if pred(k, v) {
                        *self.length -= 1;
                        let (kv, pos) = kv.remove_kv_tracking(
                            || {
                                let root = unsafe { self.dormant_root.take().unwrap().awaken() };
                                root.pop_internal_level(alloc.clone());
                                self.dormant_root = Some(DormantMutRef::new(root).1);
                            },
                            alloc.clone(),
                        );
                        self.cur_leaf_edge = Some(pos);
                        return Some(kv);
                    }
                    self.cur_leaf_edge = Some(kv.next_leaf_edge());
                }
                None
            }
            pub(super) fn size_hint(&self) -> (usize, Option<usize>) {
                (0, Some(*self.length))
            }
        }
        impl<K, V, R, F> FusedIterator for ExtractIf<'_, K, V, R, F>
        where
            K: PartialOrd,
            R: RangeBounds<K>,
            F: FnMut(&K, &mut V) -> bool,
        {
        }
        impl<'a, K, V> Iterator for Range<'a, K, V> {
            type Item = (&'a K, &'a V);
            fn next(&mut self) -> Option<(&'a K, &'a V)> {
                self.inner.next_checked()
            }
            fn last(mut self) -> Option<(&'a K, &'a V)> {
                self.next_back()
            }
            fn min(mut self) -> Option<(&'a K, &'a V)>
            where
                (&'a K, &'a V): Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<(&'a K, &'a V)>
            where
                (&'a K, &'a V): Ord,
            {
                self.next_back()
            }
        }
        impl<K, V> Default for Range<'_, K, V> {
            fn default() -> Self {
                Range { inner: Default::default() }
            }
        }
        impl<K, V> Default for RangeMut<'_, K, V> {
            fn default() -> Self {
                RangeMut { inner: Default::default(), _marker: PhantomData }
            }
        }
        impl<'a, K, V> Iterator for ValuesMut<'a, K, V> {
            type Item = &'a mut V;
            fn next(&mut self) -> Option<&'a mut V> {
                self.inner.next().map(|(_, v)| v)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
            fn last(mut self) -> Option<&'a mut V> {
                self.next_back()
            }
        }
        impl<'a, K, V> DoubleEndedIterator for ValuesMut<'a, K, V> {
            fn next_back(&mut self) -> Option<&'a mut V> {
                self.inner.next_back().map(|(_, v)| v)
            }
        }
        impl<K, V> ExactSizeIterator for ValuesMut<'_, K, V> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        unsafe impl<K, V> TrustedLen for ValuesMut<'_, K, V> {}
        impl<K, V> FusedIterator for ValuesMut<'_, K, V> {}
        impl<K, V> Default for ValuesMut<'_, K, V> {
            fn default() -> Self {
                ValuesMut { inner: Default::default() }
            }
        }
        impl<K, V, A: AllocatorClone> Iterator for IntoKeys<K, V, A> {
            type Item = K;
            fn next(&mut self) -> Option<K> {
                self.inner.next().map(|(k, _)| k)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
            fn last(mut self) -> Option<K> {
                self.next_back()
            }
            fn min(mut self) -> Option<K>
            where
                K: Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<K>
            where
                K: Ord,
            {
                self.next_back()
            }
        }
        impl<K, V, A: AllocatorClone> DoubleEndedIterator for IntoKeys<K, V, A> {
            fn next_back(&mut self) -> Option<K> {
                self.inner.next_back().map(|(k, _)| k)
            }
        }
        impl<K, V, A: AllocatorClone> ExactSizeIterator for IntoKeys<K, V, A> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        unsafe impl<K, V, A: AllocatorClone> TrustedLen for IntoKeys<K, V, A> {}
        impl<K, V, A: AllocatorClone> FusedIterator for IntoKeys<K, V, A> {}
        impl<K, V, A> Default for IntoKeys<K, V, A>
        where
            A: AllocatorClone + Default,
        {
            fn default() -> Self {
                IntoKeys { inner: Default::default() }
            }
        }
        impl<K, V, A: AllocatorClone> Iterator for IntoValues<K, V, A> {
            type Item = V;
            fn next(&mut self) -> Option<V> {
                self.inner.next().map(|(_, v)| v)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
            fn last(mut self) -> Option<V> {
                self.next_back()
            }
        }
        impl<K, V, A: AllocatorClone> DoubleEndedIterator for IntoValues<K, V, A> {
            fn next_back(&mut self) -> Option<V> {
                self.inner.next_back().map(|(_, v)| v)
            }
        }
        impl<K, V, A: AllocatorClone> ExactSizeIterator for IntoValues<K, V, A> {
            fn len(&self) -> usize {
                self.inner.len()
            }
        }
        unsafe impl<K, V, A: AllocatorClone> TrustedLen for IntoValues<K, V, A> {}
        impl<K, V, A: AllocatorClone> FusedIterator for IntoValues<K, V, A> {}
        impl<K, V, A> Default for IntoValues<K, V, A>
        where
            A: AllocatorClone + Default,
        {
            fn default() -> Self {
                IntoValues { inner: Default::default() }
            }
        }
        impl<'a, K, V> DoubleEndedIterator for Range<'a, K, V> {
            fn next_back(&mut self) -> Option<(&'a K, &'a V)> {
                self.inner.next_back_checked()
            }
        }
        impl<K, V> FusedIterator for Range<'_, K, V> {}
        impl<K, V> Clone for Range<'_, K, V> {
            fn clone(&self) -> Self {
                Range { inner: self.inner.clone() }
            }
        }
        impl<'a, K, V> Iterator for RangeMut<'a, K, V> {
            type Item = (&'a K, &'a mut V);
            fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
                self.inner.next_checked()
            }
            fn last(mut self) -> Option<(&'a K, &'a mut V)> {
                self.next_back()
            }
            fn min(mut self) -> Option<(&'a K, &'a mut V)>
            where
                (&'a K, &'a mut V): Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<(&'a K, &'a mut V)>
            where
                (&'a K, &'a mut V): Ord,
            {
                self.next_back()
            }
        }
        impl<'a, K, V> DoubleEndedIterator for RangeMut<'a, K, V> {
            fn next_back(&mut self) -> Option<(&'a K, &'a mut V)> {
                self.inner.next_back_checked()
            }
        }
        impl<K, V> FusedIterator for RangeMut<'_, K, V> {}
        impl<K: Ord, V> FromIterator<(K, V)> for BTreeMap<K, V> {
            fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> BTreeMap<K, V> {
                let mut inputs: Vec<_> = iter.into_iter().collect();
                if inputs.is_empty() {
                    return BTreeMap::new();
                }
                inputs.sort_by(|a, b| a.0.cmp(&b.0));
                BTreeMap::bulk_build_from_sorted_iter(inputs, Global)
            }
        }
        impl<K: Ord, V, A: AllocatorClone> Extend<(K, V)> for BTreeMap<K, V, A> {
            #[inline]
            fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, iter: I) {
                iter.into_iter().for_each(move |(k, v)| {
                    self.insert(k, v);
                });
            }
            #[inline]
            fn extend_one(&mut self, (k, v): (K, V)) {
                self.insert(k, v);
            }
        }
        impl<'a, K: Ord + Copy, V: Copy, A: AllocatorClone> Extend<(&'a K, &'a V)> for BTreeMap<K, V, A> {
            fn extend<I: IntoIterator<Item = (&'a K, &'a V)>>(&mut self, iter: I) {
                self.extend(iter.into_iter().map(|(&key, &value)| (key, value)));
            }
            #[inline]
            fn extend_one(&mut self, (&k, &v): (&'a K, &'a V)) {
                self.insert(k, v);
            }
        }
        impl<K: Hash, V: Hash, A: AllocatorClone> Hash for BTreeMap<K, V, A> {
            fn hash<H: Hasher>(&self, state: &mut H) {
                state.write_length_prefix(self.len());
                for elt in self {
                    elt.hash(state);
                }
            }
        }
        impl<K, V> Default for BTreeMap<K, V> {
            fn default() -> BTreeMap<K, V> {
                BTreeMap::new()
            }
        }
        impl<K: PartialEq, V: PartialEq, A: AllocatorClone> PartialEq for BTreeMap<K, V, A> {
            fn eq(&self, other: &BTreeMap<K, V, A>) -> bool {
                self.len() == other.len() && self.iter().zip(other).all(|(a, b)| a == b)
            }
        }
        impl<K: Eq, V: Eq, A: AllocatorClone> Eq for BTreeMap<K, V, A> {}
        impl<K: PartialOrd, V: PartialOrd, A: AllocatorClone> PartialOrd for BTreeMap<K, V, A> {
            #[inline]
            fn partial_cmp(&self, other: &BTreeMap<K, V, A>) -> Option<Ordering> {
                self.iter().partial_cmp(other.iter())
            }
        }
        impl<K: Ord, V: Ord, A: AllocatorClone> Ord for BTreeMap<K, V, A> {
            #[inline]
            fn cmp(&self, other: &BTreeMap<K, V, A>) -> Ordering {
                self.iter().cmp(other.iter())
            }
        }
        impl<K: Debug, V: Debug, A: AllocatorClone> Debug for BTreeMap<K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_map().entries(self.iter()).finish()
            }
        }
        impl<K, Q: ?Sized, V, A: AllocatorClone> Index<&Q> for BTreeMap<K, V, A>
        where
            K: Borrow<Q> + Ord,
            Q: Ord,
        {
            type Output = V;
            #[inline]
            fn index(&self, key: &Q) -> &V {
                self.get(key).expect("no entry found for key")
            }
        }
        impl<K: Ord, V, const N: usize> From<[(K, V); N]> for BTreeMap<K, V> {
            fn from(mut arr: [(K, V); N]) -> Self {
                if N == 0 {
                    return BTreeMap::new();
                }
                arr.sort_by(|a, b| a.0.cmp(&b.0));
                BTreeMap::bulk_build_from_sorted_iter(arr, Global)
            }
        }
        impl<K, V, A: AllocatorClone> BTreeMap<K, V, A> {
            pub fn iter(&self) -> Iter<'_, K, V> {
                if let Some(root) = &self.root {
                    let full_range = root.reborrow().full_range();
                    Iter { range: full_range, length: self.length }
                } else {
                    Iter { range: LazyLeafRange::none(), length: 0 }
                }
            }
            pub fn iter_mut(&mut self) -> IterMut<'_, K, V> {
                if let Some(root) = &mut self.root {
                    let full_range = root.borrow_valmut().full_range();
                    IterMut { range: full_range, length: self.length, _marker: PhantomData }
                } else {
                    IterMut { range: LazyLeafRange::none(), length: 0, _marker: PhantomData }
                }
            }
            pub fn keys(&self) -> Keys<'_, K, V> {
                Keys { inner: self.iter() }
            }
            pub fn values(&self) -> Values<'_, K, V> {
                Values { inner: self.iter() }
            }
            pub fn values_mut(&mut self) -> ValuesMut<'_, K, V> {
                ValuesMut { inner: self.iter_mut() }
            }
            pub const fn len(&self) -> usize {
                self.length
            }
            pub const fn is_empty(&self) -> bool {
                self.len() == 0
            }
            pub fn lower_bound<Q: ?Sized>(&self, bound: Bound<&Q>) -> Cursor<'_, K, V>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let root_node = match self.root.as_ref() {
                    None => return Cursor { current: None, root: None },
                    Some(root) => root.reborrow(),
                };
                let edge = root_node.lower_bound(SearchBound::from_range(bound));
                Cursor { current: Some(edge), root: self.root.as_ref() }
            }
            pub fn lower_bound_mut<Q: ?Sized>(&mut self, bound: Bound<&Q>) -> CursorMut<'_, K, V, A>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let (root, dormant_root) = DormantMutRef::new(&mut self.root);
                let root_node = match root.as_mut() {
                    None => {
                        return CursorMut {
                            inner: CursorMutKey {
                                current: None,
                                root: dormant_root,
                                length: &mut self.length,
                                alloc: &mut *self.alloc,
                            },
                        };
                    }
                    Some(root) => root.borrow_mut(),
                };
                let edge = root_node.lower_bound(SearchBound::from_range(bound));
                CursorMut {
                    inner: CursorMutKey {
                        current: Some(edge),
                        root: dormant_root,
                        length: &mut self.length,
                        alloc: &mut *self.alloc,
                    },
                }
            }
            pub fn upper_bound<Q: ?Sized>(&self, bound: Bound<&Q>) -> Cursor<'_, K, V>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let root_node = match self.root.as_ref() {
                    None => return Cursor { current: None, root: None },
                    Some(root) => root.reborrow(),
                };
                let edge = root_node.upper_bound(SearchBound::from_range(bound));
                Cursor { current: Some(edge), root: self.root.as_ref() }
            }
            pub fn upper_bound_mut<Q: ?Sized>(&mut self, bound: Bound<&Q>) -> CursorMut<'_, K, V, A>
            where
                K: Borrow<Q> + Ord,
                Q: Ord,
            {
                let (root, dormant_root) = DormantMutRef::new(&mut self.root);
                let root_node = match root.as_mut() {
                    None => {
                        return CursorMut {
                            inner: CursorMutKey {
                                current: None,
                                root: dormant_root,
                                length: &mut self.length,
                                alloc: &mut *self.alloc,
                            },
                        };
                    }
                    Some(root) => root.borrow_mut(),
                };
                let edge = root_node.upper_bound(SearchBound::from_range(bound));
                CursorMut {
                    inner: CursorMutKey {
                        current: Some(edge),
                        root: dormant_root,
                        length: &mut self.length,
                        alloc: &mut *self.alloc,
                    },
                }
            }
        }
        pub struct Cursor<'a, K: 'a, V: 'a> {
            current: Option<Handle<NodeRef<marker::Immut<'a>, K, V, marker::Leaf>, marker::Edge>>,
            root: Option<&'a node::Root<K, V>>,
        }
        impl<K, V> Clone for Cursor<'_, K, V> {
            fn clone(&self) -> Self {
                let Cursor { current, root } = *self;
                Cursor { current, root }
            }
        }
        impl<K: Debug, V: Debug> Debug for Cursor<'_, K, V> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("Cursor")
            }
        }
        pub struct CursorMut<
            'a,
            K: 'a,
            V: 'a,
        A = Global,
        > {
            inner: CursorMutKey<'a, K, V, A>,
        }
        impl<K: Debug, V: Debug, A> Debug for CursorMut<'_, K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("CursorMut")
            }
        }
        pub struct CursorMutKey<
            'a,
            K: 'a,
            V: 'a,
        A = Global,
        > {
            current: Option<Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>>,
            root: DormantMutRef<'a, Option<node::Root<K, V>>>,
            length: &'a mut usize,
            alloc: &'a mut A,
        }
        impl<K: Debug, V: Debug, A> Debug for CursorMutKey<'_, K, V, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("CursorMutKey")
            }
        }
        impl<'a, K, V> Cursor<'a, K, V> {
            pub fn next(&mut self) -> Option<(&'a K, &'a V)> {
                let current = self.current.take()?;
                match current.next_kv() {
                    Ok(kv) => {
                        let result = kv.into_kv();
                        self.current = Some(kv.next_leaf_edge());
                        Some(result)
                    }
                    Err(root) => {
                        self.current = Some(root.last_leaf_edge());
                        None
                    }
                }
            }
            pub fn prev(&mut self) -> Option<(&'a K, &'a V)> {
                let current = self.current.take()?;
                match current.next_back_kv() {
                    Ok(kv) => {
                        let result = kv.into_kv();
                        self.current = Some(kv.next_back_leaf_edge());
                        Some(result)
                    }
                    Err(root) => {
                        self.current = Some(root.first_leaf_edge());
                        None
                    }
                }
            }
            pub fn peek_next(&self) -> Option<(&'a K, &'a V)> {
                self.clone().next()
            }
            pub fn peek_prev(&self) -> Option<(&'a K, &'a V)> {
                self.clone().prev()
            }
        }
        impl<'a, K, V, A> CursorMut<'a, K, V, A> {
            pub fn next(&mut self) -> Option<(&K, &mut V)> {
                let (k, v) = self.inner.next()?;
                Some((&*k, v))
            }
            pub fn prev(&mut self) -> Option<(&K, &mut V)> {
                let (k, v) = self.inner.prev()?;
                Some((&*k, v))
            }
            pub fn peek_next(&mut self) -> Option<(&K, &mut V)> {
                let (k, v) = self.inner.peek_next()?;
                Some((&*k, v))
            }
            pub fn peek_prev(&mut self) -> Option<(&K, &mut V)> {
                let (k, v) = self.inner.peek_prev()?;
                Some((&*k, v))
            }
            pub fn as_cursor(&self) -> Cursor<'_, K, V> {
                self.inner.as_cursor()
            }
            pub unsafe fn with_mutable_key(self) -> CursorMutKey<'a, K, V, A> {
                self.inner
            }
        }
        impl<'a, K, V, A> CursorMutKey<'a, K, V, A> {
            pub fn next(&mut self) -> Option<(&mut K, &mut V)> {
                let current = self.current.take()?;
                match current.next_kv() {
                    Ok(mut kv) => {
                        let (k, v) = unsafe { kv.reborrow_mut().into_kv_mut() };
                        let (k, v) = (k as *mut _, v as *mut _);
                        self.current = Some(kv.next_leaf_edge());
                        Some(unsafe { (&mut *k, &mut *v) })
                    }
                    Err(root) => {
                        self.current = Some(root.last_leaf_edge());
                        None
                    }
                }
            }
            pub fn prev(&mut self) -> Option<(&mut K, &mut V)> {
                let current = self.current.take()?;
                match current.next_back_kv() {
                    Ok(mut kv) => {
                        let (k, v) = unsafe { kv.reborrow_mut().into_kv_mut() };
                        let (k, v) = (k as *mut _, v as *mut _);
                        self.current = Some(kv.next_back_leaf_edge());
                        Some(unsafe { (&mut *k, &mut *v) })
                    }
                    Err(root) => {
                        self.current = Some(root.first_leaf_edge());
                        None
                    }
                }
            }
            pub fn peek_next(&mut self) -> Option<(&mut K, &mut V)> {
                let current = self.current.as_mut()?;
                let kv = unsafe { current.reborrow_mut() }.next_kv().ok()?.into_kv_mut();
                Some(kv)
            }
            pub fn peek_prev(&mut self) -> Option<(&mut K, &mut V)> {
                let current = self.current.as_mut()?;
                let kv = unsafe { current.reborrow_mut() }.next_back_kv().ok()?.into_kv_mut();
                Some(kv)
            }
            pub fn as_cursor(&self) -> Cursor<'_, K, V> {
                Cursor {
                    root: unsafe { self.root.reborrow_shared().as_ref() },
                    current: self.current.as_ref().map(|current| current.reborrow()),
                }
            }
        }
        impl<'a, K: Ord, V, A: AllocatorClone> CursorMutKey<'a, K, V, A> {
            pub unsafe fn insert_after_unchecked(&mut self, key: K, value: V) {
                let edge = match self.current.take() {
                    None => {
                        let root = unsafe { self.root.reborrow() };
                        debug_assert!(root.is_none());
                        let mut node = NodeRef::new_leaf(self.alloc.clone());
                        let handle = unsafe { node.borrow_mut().push_with_handle(key, value) };
                        *root = Some(node.forget_type());
                        *self.length += 1;
                        self.current = Some(handle.left_edge());
                        return;
                    }
                    Some(current) => current,
                };
                let handle = edge.insert_recursing(key, value, self.alloc.clone(), |ins| {
                    drop(ins.left);
                    let root = unsafe { self.root.reborrow().as_mut().unwrap() };
                    root.push_internal_level(self.alloc.clone()).push(ins.kv.0, ins.kv.1, ins.right)
                });
                self.current = Some(handle.left_edge());
                *self.length += 1;
            }
            pub unsafe fn insert_before_unchecked(&mut self, key: K, value: V) {
                let edge = match self.current.take() {
                    None => {
                        match unsafe { self.root.reborrow() } {
                            root @ None => {
                                let mut node = NodeRef::new_leaf(self.alloc.clone());
                                let handle = unsafe { node.borrow_mut().push_with_handle(key, value) };
                                *root = Some(node.forget_type());
                                *self.length += 1;
                                self.current = Some(handle.right_edge());
                                return;
                            }
                            Some(root) => root.borrow_mut().last_leaf_edge(),
                        }
                    }
                    Some(current) => current,
                };
                let handle = edge.insert_recursing(key, value, self.alloc.clone(), |ins| {
                    drop(ins.left);
                    let root = unsafe { self.root.reborrow().as_mut().unwrap() };
                    root.push_internal_level(self.alloc.clone()).push(ins.kv.0, ins.kv.1, ins.right)
                });
                self.current = Some(handle.right_edge());
                *self.length += 1;
            }
            pub fn insert_after(&mut self, key: K, value: V) -> Result<(), UnorderedKeyError> {
                if let Some((prev, _)) = self.peek_prev() {
                    if &key <= prev {
                        return Err(UnorderedKeyError {});
                    }
                }
                if let Some((next, _)) = self.peek_next() {
                    if &key >= next {
                        return Err(UnorderedKeyError {});
                    }
                }
                unsafe {
                    self.insert_after_unchecked(key, value);
                }
                Ok(())
            }
            pub fn insert_before(&mut self, key: K, value: V) -> Result<(), UnorderedKeyError> {
                if let Some((prev, _)) = self.peek_prev() {
                    if &key <= prev {
                        return Err(UnorderedKeyError {});
                    }
                }
                if let Some((next, _)) = self.peek_next() {
                    if &key >= next {
                        return Err(UnorderedKeyError {});
                    }
                }
                unsafe {
                    self.insert_before_unchecked(key, value);
                }
                Ok(())
            }
            pub fn remove_next(&mut self) -> Option<(K, V)> {
                let current = self.current.take()?;
                if current.reborrow().next_kv().is_err() {
                    self.current = Some(current);
                    return None;
                }
                let mut emptied_internal_root = false;
                let (kv, pos) = current
                    .next_kv()
                    .ok()?
                    .remove_kv_tracking(|| emptied_internal_root = true, self.alloc.clone());
                self.current = Some(pos);
                *self.length -= 1;
                if emptied_internal_root {
                    let root = unsafe { self.root.reborrow().as_mut().unwrap() };
                    root.pop_internal_level(self.alloc.clone());
                }
                Some(kv)
            }
            pub fn remove_prev(&mut self) -> Option<(K, V)> {
                let current = self.current.take()?;
                if current.reborrow().next_back_kv().is_err() {
                    self.current = Some(current);
                    return None;
                }
                let mut emptied_internal_root = false;
                let (kv, pos) = current
                    .next_back_kv()
                    .ok()?
                    .remove_kv_tracking(|| emptied_internal_root = true, self.alloc.clone());
                self.current = Some(pos);
                *self.length -= 1;
                if emptied_internal_root {
                    let root = unsafe { self.root.reborrow().as_mut().unwrap() };
                    root.pop_internal_level(self.alloc.clone());
                }
                Some(kv)
            }
        }
        impl<'a, K: Ord, V, A: AllocatorClone> CursorMut<'a, K, V, A> {
            pub unsafe fn insert_after_unchecked(&mut self, key: K, value: V) {
                unsafe { self.inner.insert_after_unchecked(key, value) }
            }
            pub unsafe fn insert_before_unchecked(&mut self, key: K, value: V) {
                unsafe { self.inner.insert_before_unchecked(key, value) }
            }
            pub fn insert_after(&mut self, key: K, value: V) -> Result<(), UnorderedKeyError> {
                self.inner.insert_after(key, value)
            }
            pub fn insert_before(&mut self, key: K, value: V) -> Result<(), UnorderedKeyError> {
                self.inner.insert_before(key, value)
            }
            pub fn remove_next(&mut self) -> Option<(K, V)> {
                self.inner.remove_next()
            }
            pub fn remove_prev(&mut self) -> Option<(K, V)> {
                self.inner.remove_prev()
            }
        }
        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct UnorderedKeyError {}
        impl fmt::Display for UnorderedKeyError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "key is not properly ordered relative to neighbors")
            }
        }
    }
    mod mem {
        use crate::{intrinsics, mem, ptr};
        #[inline]
        pub(super) fn take_mut<T>(v: &mut T, change: impl FnOnce(T) -> T) {
            replace(v, |value| (change(value), ()))
        }
        #[inline]
        pub(super) fn replace<T, R>(v: &mut T, change: impl FnOnce(T) -> (T, R)) -> R {
            struct PanicGuard;
            impl Drop for PanicGuard {
                fn drop(&mut self) {
                    intrinsics::abort_immediate()
                }
            }
            let guard = PanicGuard;
            let value = unsafe { ptr::read(v) };
            let (new_value, ret) = change(value);
            unsafe {
                ptr::write(v, new_value);
            }
            mem::forget(guard);
            ret
        }
    }
    mod merge_iter {
        use crate::cmp::Ordering;
        use crate::fmt::{self, Debug};
        use crate::iter::FusedIterator;
        pub(super) struct MergeIterInner<I: Iterator> {
            a: I,
            b: I,
            peeked: Option<Peeked<I>>,
        }
        #[derive(Clone, Debug)]
        enum Peeked<I: Iterator> {
            A(I::Item),
            B(I::Item),
        }
        impl<I: Iterator> Clone for MergeIterInner<I>
        where
            I: Clone,
            I::Item: Clone,
        {
            fn clone(&self) -> Self {
                Self { a: self.a.clone(), b: self.b.clone(), peeked: self.peeked.clone() }
            }
        }
        impl<I: Iterator> Debug for MergeIterInner<I>
        where
            I: Debug,
            I::Item: Debug,
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("MergeIterInner").field(&self.a).field(&self.b).field(&self.peeked).finish()
            }
        }
        impl<I: Iterator> MergeIterInner<I> {
            pub(super) fn new(a: I, b: I) -> Self {
                MergeIterInner { a, b, peeked: None }
            }
            pub(super) fn nexts<Cmp: Fn(&I::Item, &I::Item) -> Ordering>(
                &mut self,
                cmp: Cmp,
            ) -> (Option<I::Item>, Option<I::Item>)
            where
                I: FusedIterator,
            {
                let mut a_next;
                let mut b_next;
                match self.peeked.take() {
                    Some(Peeked::A(next)) => {
                        a_next = Some(next);
                        b_next = self.b.next();
                    }
                    Some(Peeked::B(next)) => {
                        b_next = Some(next);
                        a_next = self.a.next();
                    }
                    None => {
                        a_next = self.a.next();
                        b_next = self.b.next();
                    }
                }
                if let (Some(a1), Some(b1)) = (&a_next, &b_next) {
                    match cmp(a1, b1) {
                        Ordering::Less => self.peeked = b_next.take().map(Peeked::B),
                        Ordering::Greater => self.peeked = a_next.take().map(Peeked::A),
                        Ordering::Equal => (),
                    }
                }
                (a_next, b_next)
            }
            pub(super) fn lens(&self) -> (usize, usize)
            where
                I: ExactSizeIterator,
            {
                match self.peeked {
                    Some(Peeked::A(_)) => (1 + self.a.len(), self.b.len()),
                    Some(Peeked::B(_)) => (self.a.len(), 1 + self.b.len()),
                    _ => (self.a.len(), self.b.len()),
                }
            }
        }
    }
    mod navigate {
        use crate::borrow::Borrow;
        use crate::ops::RangeBounds;
        use crate::{hint, ptr};
        use super::node::ForceResult::*;
        use super::node::{Handle, NodeRef, marker};
        use super::search::SearchBound;
        use crate::alloc::AllocatorClone;
        pub(super) struct LeafRange<BorrowType, K, V> {
            front: Option<Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>>,
            back: Option<Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>>,
        }
        impl<'a, K: 'a, V: 'a> Clone for LeafRange<marker::Immut<'a>, K, V> {
            fn clone(&self) -> Self {
                LeafRange { front: self.front.clone(), back: self.back.clone() }
            }
        }
        impl<B, K, V> Default for LeafRange<B, K, V> {
            fn default() -> Self {
                LeafRange { front: None, back: None }
            }
        }
        impl<BorrowType, K, V> LeafRange<BorrowType, K, V> {
            pub(super) fn none() -> Self {
                LeafRange { front: None, back: None }
            }
            fn is_empty(&self) -> bool {
                self.front == self.back
            }
            pub(super) fn reborrow(&self) -> LeafRange<marker::Immut<'_>, K, V> {
                LeafRange {
                    front: self.front.as_ref().map(|f| f.reborrow()),
                    back: self.back.as_ref().map(|b| b.reborrow()),
                }
            }
        }
        impl<'a, K, V> LeafRange<marker::Immut<'a>, K, V> {
            #[inline]
            pub(super) fn next_checked(&mut self) -> Option<(&'a K, &'a V)> {
                self.perform_next_checked(|kv| kv.into_kv())
            }
            #[inline]
            pub(super) fn next_back_checked(&mut self) -> Option<(&'a K, &'a V)> {
                self.perform_next_back_checked(|kv| kv.into_kv())
            }
        }
        impl<'a, K, V> LeafRange<marker::ValMut<'a>, K, V> {
            #[inline]
            pub(super) fn next_checked(&mut self) -> Option<(&'a K, &'a mut V)> {
                self.perform_next_checked(|kv| unsafe { ptr::read(kv) }.into_kv_valmut())
            }
            #[inline]
            pub(super) fn next_back_checked(&mut self) -> Option<(&'a K, &'a mut V)> {
                self.perform_next_back_checked(|kv| unsafe { ptr::read(kv) }.into_kv_valmut())
            }
        }
        impl<BorrowType: marker::BorrowType, K, V> LeafRange<BorrowType, K, V> {
            fn perform_next_checked<F, R>(&mut self, f: F) -> Option<R>
            where
                F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
            {
                if self.is_empty() {
                    None
                } else {
                    Some(unsafe { self.front.as_mut().unwrap().perform_next_unchecked(f) })
                }
            }
            fn perform_next_back_checked<F, R>(&mut self, f: F) -> Option<R>
            where
                F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
            {
                if self.is_empty() {
                    None
                } else {
                    Some(unsafe { self.back.as_mut().unwrap().perform_next_back_unchecked(f) })
                }
            }
        }
        enum LazyLeafHandle<BorrowType, K, V> {
            Root(NodeRef<BorrowType, K, V, marker::LeafOrInternal>),
            Edge(Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>),
        }
        impl<'a, K: 'a, V: 'a> Clone for LazyLeafHandle<marker::Immut<'a>, K, V> {
            fn clone(&self) -> Self {
                match self {
                    LazyLeafHandle::Root(root) => LazyLeafHandle::Root(*root),
                    LazyLeafHandle::Edge(edge) => LazyLeafHandle::Edge(*edge),
                }
            }
        }
        impl<BorrowType, K, V> LazyLeafHandle<BorrowType, K, V> {
            fn reborrow(&self) -> LazyLeafHandle<marker::Immut<'_>, K, V> {
                match self {
                    LazyLeafHandle::Root(root) => LazyLeafHandle::Root(root.reborrow()),
                    LazyLeafHandle::Edge(edge) => LazyLeafHandle::Edge(edge.reborrow()),
                }
            }
        }
        pub(super) struct LazyLeafRange<BorrowType, K, V> {
            front: Option<LazyLeafHandle<BorrowType, K, V>>,
            back: Option<LazyLeafHandle<BorrowType, K, V>>,
        }
        impl<B, K, V> Default for LazyLeafRange<B, K, V> {
            fn default() -> Self {
                LazyLeafRange { front: None, back: None }
            }
        }
        impl<'a, K: 'a, V: 'a> Clone for LazyLeafRange<marker::Immut<'a>, K, V> {
            fn clone(&self) -> Self {
                LazyLeafRange { front: self.front.clone(), back: self.back.clone() }
            }
        }
        impl<BorrowType, K, V> LazyLeafRange<BorrowType, K, V> {
            pub(super) fn none() -> Self {
                LazyLeafRange { front: None, back: None }
            }
            pub(super) fn reborrow(&self) -> LazyLeafRange<marker::Immut<'_>, K, V> {
                LazyLeafRange {
                    front: self.front.as_ref().map(|f| f.reborrow()),
                    back: self.back.as_ref().map(|b| b.reborrow()),
                }
            }
        }
        impl<'a, K, V> LazyLeafRange<marker::Immut<'a>, K, V> {
            #[inline]
            pub(super) unsafe fn next_unchecked(&mut self) -> (&'a K, &'a V) {
                unsafe { self.init_front().unwrap().next_unchecked() }
            }
            #[inline]
            pub(super) unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a V) {
                unsafe { self.init_back().unwrap().next_back_unchecked() }
            }
        }
        impl<'a, K, V> LazyLeafRange<marker::ValMut<'a>, K, V> {
            #[inline]
            pub(super) unsafe fn next_unchecked(&mut self) -> (&'a K, &'a mut V) {
                unsafe { self.init_front().unwrap().next_unchecked() }
            }
            #[inline]
            pub(super) unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a mut V) {
                unsafe { self.init_back().unwrap().next_back_unchecked() }
            }
        }
        impl<K, V> LazyLeafRange<marker::Dying, K, V> {
            fn take_front(
                &mut self,
            ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge>> {
                match self.front.take()? {
                    LazyLeafHandle::Root(root) => Some(root.first_leaf_edge()),
                    LazyLeafHandle::Edge(edge) => Some(edge),
                }
            }
            #[inline]
            pub(super) unsafe fn deallocating_next_unchecked<A: AllocatorClone>(
                &mut self,
                alloc: A,
            ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
                debug_assert!(self.front.is_some());
                let front = self.init_front().unwrap();
                unsafe { front.deallocating_next_unchecked(alloc) }
            }
            #[inline]
            pub(super) unsafe fn deallocating_next_back_unchecked<A: AllocatorClone>(
                &mut self,
                alloc: A,
            ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
                debug_assert!(self.back.is_some());
                let back = self.init_back().unwrap();
                unsafe { back.deallocating_next_back_unchecked(alloc) }
            }
            #[inline]
            pub(super) fn deallocating_end<A: AllocatorClone>(&mut self, alloc: A) {
                if let Some(front) = self.take_front() {
                    front.deallocating_end(alloc)
                }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V> LazyLeafRange<BorrowType, K, V> {
            fn init_front(
                &mut self,
            ) -> Option<&mut Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>> {
                if let Some(LazyLeafHandle::Root(root)) = &self.front {
                    self.front = Some(LazyLeafHandle::Edge(unsafe { ptr::read(root) }.first_leaf_edge()));
                }
                match &mut self.front {
                    None => None,
                    Some(LazyLeafHandle::Edge(edge)) => Some(edge),
                    Some(LazyLeafHandle::Root(_)) => unsafe { hint::unreachable_unchecked() },
                }
            }
            fn init_back(
                &mut self,
            ) -> Option<&mut Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>> {
                if let Some(LazyLeafHandle::Root(root)) = &self.back {
                    self.back = Some(LazyLeafHandle::Edge(unsafe { ptr::read(root) }.last_leaf_edge()));
                }
                match &mut self.back {
                    None => None,
                    Some(LazyLeafHandle::Edge(edge)) => Some(edge),
                    Some(LazyLeafHandle::Root(_)) => unsafe { hint::unreachable_unchecked() },
                }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
            unsafe fn find_leaf_edges_spanning_range<Q: ?Sized, R>(
                self,
                range: R,
            ) -> LeafRange<BorrowType, K, V>
            where
                Q: Ord,
                K: Borrow<Q>,
                R: RangeBounds<Q>,
            {
                match self.search_tree_for_bifurcation(&range) {
                    Err(_) => LeafRange::none(),
                    Ok((
                        node,
                        lower_edge_idx,
                        upper_edge_idx,
                        mut lower_child_bound,
                        mut upper_child_bound,
                    )) => {
                        let mut lower_edge = unsafe { Handle::new_edge(ptr::read(&node), lower_edge_idx) };
                        let mut upper_edge = unsafe { Handle::new_edge(node, upper_edge_idx) };
                        loop {
                            match (lower_edge.force(), upper_edge.force()) {
                                (Leaf(f), Leaf(b)) => return LeafRange { front: Some(f), back: Some(b) },
                                (Internal(f), Internal(b)) => {
                                    (lower_edge, lower_child_bound) =
                                        f.descend().find_lower_bound_edge(lower_child_bound);
                                    (upper_edge, upper_child_bound) =
                                        b.descend().find_upper_bound_edge(upper_child_bound);
                                }
                                _ => unreachable!("BTreeMap has different depths"),
                            }
                        }
                    }
                }
            }
        }
        fn full_range<BorrowType: marker::BorrowType, K, V>(
            root1: NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
            root2: NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
        ) -> LazyLeafRange<BorrowType, K, V> {
            LazyLeafRange {
                front: Some(LazyLeafHandle::Root(root1)),
                back: Some(LazyLeafHandle::Root(root2)),
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Immut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) fn range_search<Q, R>(self, range: R) -> LeafRange<marker::Immut<'a>, K, V>
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
                R: RangeBounds<Q>,
            {
                unsafe { self.find_leaf_edges_spanning_range(range) }
            }
            pub(super) fn full_range(self) -> LazyLeafRange<marker::Immut<'a>, K, V> {
                full_range(self, self)
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::ValMut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) fn range_search<Q, R>(self, range: R) -> LeafRange<marker::ValMut<'a>, K, V>
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
                R: RangeBounds<Q>,
            {
                unsafe { self.find_leaf_edges_spanning_range(range) }
            }
            pub(super) fn full_range(self) -> LazyLeafRange<marker::ValMut<'a>, K, V> {
                let self2 = unsafe { ptr::read(&self) };
                full_range(self, self2)
            }
        }
        impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
            pub(super) fn full_range(self) -> LazyLeafRange<marker::Dying, K, V> {
                let self2 = unsafe { ptr::read(&self) };
                full_range(self, self2)
            }
        }
        impl<BorrowType: marker::BorrowType, K, V>
            Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
        {
            pub(super) fn next_kv(
                self,
            ) -> Result<
                Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>,
                NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
            > {
                let mut edge = self.forget_node_type();
                loop {
                    edge = match edge.right_kv() {
                        Ok(kv) => return Ok(kv),
                        Err(last_edge) => match last_edge.into_node().ascend() {
                            Ok(parent_edge) => parent_edge.forget_node_type(),
                            Err(root) => return Err(root),
                        },
                    }
                }
            }
            pub(super) fn next_back_kv(
                self,
            ) -> Result<
                Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>,
                NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
            > {
                let mut edge = self.forget_node_type();
                loop {
                    edge = match edge.left_kv() {
                        Ok(kv) => return Ok(kv),
                        Err(last_edge) => match last_edge.into_node().ascend() {
                            Ok(parent_edge) => parent_edge.forget_node_type(),
                            Err(root) => return Err(root),
                        },
                    }
                }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V>
            Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>
        {
            fn next_kv(
                self,
            ) -> Result<
                Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::KV>,
                NodeRef<BorrowType, K, V, marker::Internal>,
            > {
                let mut edge = self;
                loop {
                    edge = match edge.right_kv() {
                        Ok(internal_kv) => return Ok(internal_kv),
                        Err(last_edge) => match last_edge.into_node().ascend() {
                            Ok(parent_edge) => parent_edge,
                            Err(root) => return Err(root),
                        },
                    }
                }
            }
        }
        impl<K, V> Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge> {
            unsafe fn deallocating_next<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> Option<(Self, Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>)>
            {
                let mut edge = self.forget_node_type();
                loop {
                    edge = match edge.right_kv() {
                        Ok(kv) => return Some((unsafe { ptr::read(&kv) }.next_leaf_edge(), kv)),
                        Err(last_edge) => {
                            match unsafe { last_edge.into_node().deallocate_and_ascend(alloc.clone()) } {
                                Some(parent_edge) => parent_edge.forget_node_type(),
                                None => return None,
                            }
                        }
                    }
                }
            }
            unsafe fn deallocating_next_back<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> Option<(Self, Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>)>
            {
                let mut edge = self.forget_node_type();
                loop {
                    edge = match edge.left_kv() {
                        Ok(kv) => return Some((unsafe { ptr::read(&kv) }.next_back_leaf_edge(), kv)),
                        Err(last_edge) => {
                            match unsafe { last_edge.into_node().deallocate_and_ascend(alloc.clone()) } {
                                Some(parent_edge) => parent_edge.forget_node_type(),
                                None => return None,
                            }
                        }
                    }
                }
            }
            fn deallocating_end<A: AllocatorClone>(self, alloc: A) {
                let mut edge = self.forget_node_type();
                while let Some(parent_edge) =
                    unsafe { edge.into_node().deallocate_and_ascend(alloc.clone()) }
                {
                    edge = parent_edge.forget_node_type();
                }
            }
        }
        impl<'a, K, V> Handle<NodeRef<marker::Immut<'a>, K, V, marker::Leaf>, marker::Edge> {
            unsafe fn next_unchecked(&mut self) -> (&'a K, &'a V) {
                unsafe { self.perform_next_unchecked(|node| node.into_kv()) }
            }
            unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a V) {
                unsafe { self.perform_next_back_unchecked(|node| node.into_kv()) }
            }
        }
        impl<'a, K, V> Handle<NodeRef<marker::ValMut<'a>, K, V, marker::Leaf>, marker::Edge> {
            unsafe fn next_unchecked(&mut self) -> (&'a K, &'a mut V) {
                unsafe { self.perform_next_unchecked(|kv| ptr::read(kv).into_kv_valmut()) }
            }
            unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a mut V) {
                unsafe { self.perform_next_back_unchecked(|kv| ptr::read(kv).into_kv_valmut()) }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V>
            Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
        {
            unsafe fn perform_next_unchecked<F, R>(&mut self, f: F) -> R
            where
                F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
            {
                let idx = self.idx();
                let len = self.reborrow().into_node().len();
                if idx < len {
                    let node = unsafe { ptr::read(self) }.into_node();
                    *self = unsafe { Handle::new_edge(ptr::read(&node), idx + 1) };
                    f(&unsafe { Handle::new_kv(node, idx) }.forget_node_type())
                } else {
                    let kv = super::mem::replace(self, |leaf_edge| {
                        let kv = leaf_edge.next_kv().ok().unwrap();
                        (unsafe { ptr::read(&kv) }.next_leaf_edge(), kv)
                    });
                    f(&kv)
                }
            }
            unsafe fn perform_next_back_unchecked<F, R>(&mut self, f: F) -> R
            where
                F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
            {
                let idx = self.idx();
                if idx > 0 {
                    let node = unsafe { ptr::read(self) }.into_node();
                    *self = unsafe { Handle::new_edge(ptr::read(&node), idx - 1) };
                    f(&unsafe { Handle::new_kv(node, idx - 1) }.forget_node_type())
                } else {
                    let kv = super::mem::replace(self, |leaf_edge| {
                        let kv = leaf_edge.next_back_kv().ok().unwrap();
                        (unsafe { ptr::read(&kv) }.next_back_leaf_edge(), kv)
                    });
                    f(&kv)
                }
            }
        }
        impl<K, V> Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge> {
            unsafe fn deallocating_next_unchecked<A: AllocatorClone>(
                &mut self,
                alloc: A,
            ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
                super::mem::replace(self, |leaf_edge| unsafe {
                    leaf_edge.deallocating_next(alloc).unwrap()
                })
            }
            unsafe fn deallocating_next_back_unchecked<A: AllocatorClone>(
                &mut self,
                alloc: A,
            ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
                super::mem::replace(self, |leaf_edge| unsafe {
                    leaf_edge.deallocating_next_back(alloc).unwrap()
                })
            }
        }
        impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
            #[inline]
            pub(super) fn first_leaf_edge(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
                let mut node = self;
                loop {
                    match node.force() {
                        Leaf(leaf) => return leaf.first_edge(),
                        Internal(internal) => node = internal.first_edge().descend(),
                    }
                }
            }
            #[inline]
            pub(super) fn last_leaf_edge(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
                let mut node = self;
                loop {
                    match node.force() {
                        Leaf(leaf) => return leaf.last_edge(),
                        Internal(internal) => node = internal.last_edge().descend(),
                    }
                }
            }
        }
        pub(super) enum Position<BorrowType, K, V> {
            Leaf(NodeRef<BorrowType, K, V, marker::Leaf>),
            Internal(NodeRef<BorrowType, K, V, marker::Internal>),
            InternalKV,
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Immut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) fn visit_nodes_in_order<F>(self, mut visit: F)
            where
                F: FnMut(Position<marker::Immut<'a>, K, V>),
            {
                match self.force() {
                    Leaf(leaf) => visit(Position::Leaf(leaf)),
                    Internal(internal) => {
                        visit(Position::Internal(internal));
                        let mut edge = internal.first_edge();
                        loop {
                            edge = match edge.descend().force() {
                                Leaf(leaf) => {
                                    visit(Position::Leaf(leaf));
                                    match edge.next_kv() {
                                        Ok(kv) => {
                                            visit(Position::InternalKV);
                                            kv.right_edge()
                                        }
                                        Err(_) => return,
                                    }
                                }
                                Internal(internal) => {
                                    visit(Position::Internal(internal));
                                    internal.first_edge()
                                }
                            }
                        }
                    }
                }
            }
            pub(super) fn calc_length(self) -> usize {
                let mut result = 0;
                self.visit_nodes_in_order(|pos| match pos {
                    Position::Leaf(node) => result += node.len(),
                    Position::Internal(node) => result += node.len(),
                    Position::InternalKV => (),
                });
                result
            }
        }
        impl<BorrowType: marker::BorrowType, K, V>
            Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>
        {
            pub(super) fn next_leaf_edge(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
                match self.force() {
                    Leaf(leaf_kv) => leaf_kv.right_edge(),
                    Internal(internal_kv) => {
                        let next_internal_edge = internal_kv.right_edge();
                        next_internal_edge.descend().first_leaf_edge()
                    }
                }
            }
            pub(super) fn next_back_leaf_edge(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
                match self.force() {
                    Leaf(leaf_kv) => leaf_kv.left_edge(),
                    Internal(internal_kv) => {
                        let next_internal_edge = internal_kv.left_edge();
                        next_internal_edge.descend().last_leaf_edge()
                    }
                }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
            pub(super) fn lower_bound<Q: ?Sized>(
                self,
                mut bound: SearchBound<&Q>,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
            where
                Q: Ord,
                K: Borrow<Q>,
            {
                let mut node = self;
                loop {
                    let (edge, new_bound) = node.find_lower_bound_edge(bound);
                    match edge.force() {
                        Leaf(edge) => return edge,
                        Internal(edge) => {
                            node = edge.descend();
                            bound = new_bound;
                        }
                    }
                }
            }
            pub(super) fn upper_bound<Q: ?Sized>(
                self,
                mut bound: SearchBound<&Q>,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
            where
                Q: Ord,
                K: Borrow<Q>,
            {
                let mut node = self;
                loop {
                    let (edge, new_bound) = node.find_upper_bound_edge(bound);
                    match edge.force() {
                        Leaf(edge) => return edge,
                        Internal(edge) => {
                            node = edge.descend();
                            bound = new_bound;
                        }
                    }
                }
            }
        }
        impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
            pub(super) unsafe fn drop_tree<A: AllocatorClone>(self, alloc: A) {
                struct DropGuard<K, V, A: AllocatorClone> {
                    node: Option<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>>,
                    alloc: A,
                }
                impl<K, V, A: AllocatorClone> Drop for DropGuard<K, V, A> {
                    fn drop(&mut self) {
                        if let Some(cur) = self.node.take() {
                            let mut next =
                                unsafe { deallocate_and_next_postorder_node(cur, self.alloc.clone()) };
                            while let Some(mut node) = next {
                                unsafe { node.drop_kvs() };
                                next =
                                    unsafe { deallocate_and_next_postorder_node(node, self.alloc.clone()) }
                            }
                        }
                    }
                }
                unsafe fn deallocate_and_next_postorder_node<K, V, A: AllocatorClone>(
                    node: NodeRef<marker::Dying, K, V, marker::LeafOrInternal>,
                    alloc: A,
                ) -> Option<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>> {
                    let parent = unsafe { node.deallocate_and_ascend(alloc) }?;
                    Some(match parent.right_kv() {
                        Ok(kv) => kv.right_edge().descend().first_leaf_edge().into_node().forget_type(),
                        Err(last_edge) => last_edge.into_node().forget_type(),
                    })
                }
                let node = self.first_leaf_edge().into_node().forget_type();
                let mut guard = DropGuard { node: Some(node), alloc };
                loop {
                    unsafe { guard.node.as_mut().unwrap().drop_kvs() };
                    if let Some(next) = unsafe {
                        deallocate_and_next_postorder_node(guard.node.take().unwrap(), guard.alloc.clone())
                    } {
                        guard.node = Some(next);
                    } else {
                        return;
                    }
                }
            }
        }
    }
    mod node {

        use crate::marker::PhantomData;
        use crate::mem::{self, MaybeUninit};
        use crate::num::NonZero;
        use crate::ptr::{self, NonNull};
        use crate::slice::SliceIndex;
        use crate::alloc::{Allocator, AllocatorClone, Layout};
        use crate::boxed::Box;
        const B: usize = 6;
        pub(super) const CAPACITY: usize = 2 * B - 1;
        pub(super) const MIN_LEN_AFTER_SPLIT: usize = B - 1;
        const KV_IDX_CENTER: usize = B - 1;
        const EDGE_IDX_LEFT_OF_CENTER: usize = B - 1;
        const EDGE_IDX_RIGHT_OF_CENTER: usize = B;
        struct LeafNode<K, V> {
            parent: Option<NonNull<InternalNode<K, V>>>,
            parent_idx: MaybeUninit<u16>,
            len: u16,
            keys: [MaybeUninit<K>; CAPACITY],
            vals: [MaybeUninit<V>; CAPACITY],
        }
        impl<K, V> LeafNode<K, V> {
            unsafe fn init(this: *mut Self) {
                unsafe {
                    (&raw mut (*this).parent).write(None);
                    (&raw mut (*this).len).write(0);
                }
            }
            fn new<A: AllocatorClone>(alloc: A) -> Box<Self, A> {
                let mut leaf = Box::new_uninit_in(alloc);
                unsafe { LeafNode::init(leaf.as_mut_ptr()) };
                unsafe { leaf.assume_init() }
            }
        }
        #[repr(C)]
        struct InternalNode<K, V> {
            data: LeafNode<K, V>,
            edges: [MaybeUninit<BoxedNode<K, V>>; 2 * B],
        }
        impl<K, V> InternalNode<K, V> {
            unsafe fn new<A: AllocatorClone>(alloc: A) -> Box<Self, A> {
                let mut node = Box::<Self, _>::new_uninit_in(alloc);
                unsafe { LeafNode::init(&raw mut (*node.as_mut_ptr()).data) };
                unsafe { node.assume_init() }
            }
        }
        type BoxedNode<K, V> = NonNull<LeafNode<K, V>>;
        pub(super) struct NodeRef<BorrowType, K, V, Type> {
            height: usize,
            node: NonNull<LeafNode<K, V>>,
            _marker: PhantomData<(BorrowType, Type)>,
        }
        pub(super) type Root<K, V> = NodeRef<marker::Owned, K, V, marker::LeafOrInternal>;
        impl<'a, K: 'a, V: 'a, Type> Copy for NodeRef<marker::Immut<'a>, K, V, Type> {}
        impl<'a, K: 'a, V: 'a, Type> Clone for NodeRef<marker::Immut<'a>, K, V, Type> {
            fn clone(&self) -> Self {
                *self
            }
        }
        unsafe impl<BorrowType, K: Sync, V: Sync, Type> Sync for NodeRef<BorrowType, K, V, Type> {}
        unsafe impl<K: Sync, V: Sync, Type> Send for NodeRef<marker::Immut<'_>, K, V, Type> {}
        unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Mut<'_>, K, V, Type> {}
        unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::ValMut<'_>, K, V, Type> {}
        unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Owned, K, V, Type> {}
        unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Dying, K, V, Type> {}
        impl<K, V> NodeRef<marker::Owned, K, V, marker::Leaf> {
            pub(super) fn new_leaf<A: AllocatorClone>(alloc: A) -> Self {
                Self::from_new_leaf(LeafNode::new(alloc))
            }
            fn from_new_leaf<A: AllocatorClone>(leaf: Box<LeafNode<K, V>, A>) -> Self {
                let (node, _alloc) = Box::into_non_null_with_allocator(leaf);
                NodeRef { height: 0, node, _marker: PhantomData }
            }
        }
        impl<K, V> NodeRef<marker::Owned, K, V, marker::Internal> {
            fn new_internal<A: AllocatorClone>(child: Root<K, V>, alloc: A) -> Self {
                let mut new_node = unsafe { InternalNode::new(alloc) };
                new_node.edges[0].write(child.node);
                NodeRef::from_new_internal(new_node, NonZero::new(child.height + 1).unwrap())
            }
            fn from_new_internal<A: AllocatorClone>(
                internal: Box<InternalNode<K, V>, A>,
                height: NonZero<usize>,
            ) -> Self {
                let (node, _alloc) = Box::into_non_null_with_allocator(internal);
                let mut this = NodeRef { height: height.into(), node: node.cast(), _marker: PhantomData };
                this.borrow_mut().correct_all_childrens_parent_links();
                this
            }
        }
        impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
            fn from_internal(node: NonNull<InternalNode<K, V>>, height: usize) -> Self {
                debug_assert!(height > 0);
                NodeRef { height, node: node.cast(), _marker: PhantomData }
            }
        }
        impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
            fn as_internal_ptr(this: &Self) -> *mut InternalNode<K, V> {
                this.node.as_ptr() as *mut InternalNode<K, V>
            }
        }
        impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
            fn as_internal_mut(&mut self) -> &mut InternalNode<K, V> {
                let ptr = Self::as_internal_ptr(self);
                unsafe { &mut *ptr }
            }
        }
        impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
            pub(super) fn len(&self) -> usize {
                unsafe { usize::from((*Self::as_leaf_ptr(self)).len) }
            }
            pub(super) fn height(&self) -> usize {
                self.height
            }
            pub(super) fn reborrow(&self) -> NodeRef<marker::Immut<'_>, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            fn as_leaf_ptr(this: &Self) -> *mut LeafNode<K, V> {
                this.node.as_ptr()
            }
        }
        impl<BorrowType: marker::BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
            pub(super) fn ascend(
                self,
            ) -> Result<Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>, Self> {
                const {
                    assert!(BorrowType::TRAVERSAL_PERMIT);
                }
                let leaf_ptr: *const _ = Self::as_leaf_ptr(&self);
                unsafe { (*leaf_ptr).parent }
                    .as_ref()
                    .map(|parent| Handle {
                        node: NodeRef::from_internal(*parent, self.height + 1),
                        idx: unsafe { usize::from((*leaf_ptr).parent_idx.assume_init()) },
                        _marker: PhantomData,
                    })
                    .ok_or(self)
            }
            pub(super) fn first_edge(self) -> Handle<Self, marker::Edge> {
                unsafe { Handle::new_edge(self, 0) }
            }
            pub(super) fn last_edge(self) -> Handle<Self, marker::Edge> {
                let len = self.len();
                unsafe { Handle::new_edge(self, len) }
            }
            pub(super) fn first_kv(self) -> Handle<Self, marker::KV> {
                let len = self.len();
                assert!(len > 0);
                unsafe { Handle::new_kv(self, 0) }
            }
            pub(super) fn last_kv(self) -> Handle<Self, marker::KV> {
                let len = self.len();
                assert!(len > 0);
                unsafe { Handle::new_kv(self, len - 1) }
            }
        }
        impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
            fn eq(&self, other: &Self) -> bool {
                let Self { node, height, _marker } = self;
                if node.eq(&other.node) {
                    debug_assert_eq!(*height, other.height);
                    true
                } else {
                    false
                }
            }
        }
        impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Immut<'a>, K, V, Type> {
            fn into_leaf(self) -> &'a LeafNode<K, V> {
                let ptr = Self::as_leaf_ptr(&self);
                unsafe { &*ptr }
            }
            pub(super) fn keys(&self) -> &[K] {
                let leaf = self.into_leaf();
                unsafe { leaf.keys.get_unchecked(..usize::from(leaf.len)).assume_init_ref() }
            }
        }
        impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
            pub(super) unsafe fn deallocate_and_ascend<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::Internal>, marker::Edge>> {
                let height = self.height;
                let node = self.node;
                let ret = self.ascend().ok();
                unsafe {
                    alloc.deallocate(
                        node.cast(),
                        if height > 0 {
                            Layout::new::<InternalNode<K, V>>()
                        } else {
                            Layout::new::<LeafNode<K, V>>()
                        },
                    );
                }
                ret
            }
            pub(super) unsafe fn drop_kvs(&mut self) {
                struct DropGuard<'a, K, V> {
                    node: &'a NodeRef<marker::Dying, K, V, marker::LeafOrInternal>,
                    idx: usize,
                }
                impl<'a, K, V> Drop for DropGuard<'a, K, V> {
                    fn drop(&mut self) {
                        let len = self.node.len();
                        for i in self.idx..len {
                            unsafe {
                                let kv = Handle::new_kv(ptr::read(self.node), i);
                                kv.drop_key_val();
                            }
                        }
                    }
                }
                let len = self.len();
                for idx in 0..len {
                    let guard = DropGuard { node: self, idx: idx + 1 };
                    unsafe {
                        let kv = Handle::new_kv(ptr::read(self), idx);
                        kv.drop_key_val();
                    }
                    crate::mem::forget(guard);
                }
            }
        }
        impl<'a, K, V, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
            unsafe fn reborrow_mut(&mut self) -> NodeRef<marker::Mut<'_>, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            fn as_leaf_mut(&mut self) -> &mut LeafNode<K, V> {
                let ptr = Self::as_leaf_ptr(self);
                unsafe { &mut *ptr }
            }
            fn into_leaf_mut(mut self) -> &'a mut LeafNode<K, V> {
                let ptr = Self::as_leaf_ptr(&mut self);
                unsafe { &mut *ptr }
            }
            pub(super) fn dormant(&self) -> NodeRef<marker::DormantMut, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        impl<K, V, Type> NodeRef<marker::DormantMut, K, V, Type> {
            pub(super) unsafe fn awaken<'a>(self) -> NodeRef<marker::Mut<'a>, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        impl<K, V, Type> NodeRef<marker::Dying, K, V, Type> {
            fn as_leaf_dying(&mut self) -> &mut LeafNode<K, V> {
                let ptr = Self::as_leaf_ptr(self);
                unsafe { &mut *ptr }
            }
        }
        impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
            unsafe fn key_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
            where
                I: SliceIndex<[MaybeUninit<K>], Output = Output>,
            {
                unsafe { self.as_leaf_mut().keys.as_mut_slice().get_unchecked_mut(index) }
            }
            unsafe fn val_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
            where
                I: SliceIndex<[MaybeUninit<V>], Output = Output>,
            {
                unsafe { self.as_leaf_mut().vals.as_mut_slice().get_unchecked_mut(index) }
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
            unsafe fn edge_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
            where
                I: SliceIndex<[MaybeUninit<BoxedNode<K, V>>], Output = Output>,
            {
                unsafe { self.as_internal_mut().edges.as_mut_slice().get_unchecked_mut(index) }
            }
        }
        impl<'a, K, V, Type> NodeRef<marker::ValMut<'a>, K, V, Type> {
            unsafe fn into_key_val_mut_at(mut self, idx: usize) -> (&'a K, &'a mut V) {
                let leaf = Self::as_leaf_ptr(&mut self);
                let keys = unsafe { &raw const (*leaf).keys };
                let vals = unsafe { &raw mut (*leaf).vals };
                let keys: *const [_] = keys;
                let vals: *mut [_] = vals;
                let key = unsafe { (&*keys.get_unchecked(idx)).assume_init_ref() };
                let val = unsafe { (&mut *vals.get_unchecked_mut(idx)).assume_init_mut() };
                (key, val)
            }
        }
        impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
            pub(super) fn len_mut(&mut self) -> &mut u16 {
                &mut self.as_leaf_mut().len
            }
        }
        impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
            unsafe fn correct_childrens_parent_links<R: Iterator<Item = usize>>(&mut self, range: R) {
                for i in range {
                    debug_assert!(i <= self.len());
                    unsafe { Handle::new_edge(self.reborrow_mut(), i) }.correct_parent_link();
                }
            }
            fn correct_all_childrens_parent_links(&mut self) {
                let len = self.len();
                unsafe { self.correct_childrens_parent_links(0..=len) };
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
            fn set_parent_link(&mut self, parent: NonNull<InternalNode<K, V>>, parent_idx: usize) {
                let leaf = Self::as_leaf_ptr(self);
                unsafe { (*leaf).parent = Some(parent) };
                unsafe { (*leaf).parent_idx.write(parent_idx as u16) };
            }
        }
        impl<K, V> NodeRef<marker::Owned, K, V, marker::LeafOrInternal> {
            fn clear_parent_link(&mut self) {
                let mut root_node = self.borrow_mut();
                let leaf = root_node.as_leaf_mut();
                leaf.parent = None;
            }
        }
        impl<K, V> NodeRef<marker::Owned, K, V, marker::LeafOrInternal> {
            pub(super) fn new<A: AllocatorClone>(alloc: A) -> Self {
                NodeRef::new_leaf(alloc).forget_type()
            }
            pub(super) fn push_internal_level<A: AllocatorClone>(
                &mut self,
                alloc: A,
            ) -> NodeRef<marker::Mut<'_>, K, V, marker::Internal> {
                super::mem::take_mut(self, |old_root| NodeRef::new_internal(old_root, alloc).forget_type());
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            pub(super) fn pop_internal_level<A: AllocatorClone>(&mut self, alloc: A) {
                assert!(self.height > 0);
                let top = self.node;
                let mut internal_self = unsafe { self.borrow_mut().cast_to_internal_unchecked() };
                let internal_node = internal_self.as_internal_mut();
                self.node = unsafe { internal_node.edges[0].assume_init_read() };
                self.height -= 1;
                self.clear_parent_link();
                unsafe {
                    alloc.deallocate(top.cast(), Layout::new::<InternalNode<K, V>>());
                }
            }
        }
        impl<K, V, Type> NodeRef<marker::Owned, K, V, Type> {
            pub(super) fn borrow_mut(&mut self) -> NodeRef<marker::Mut<'_>, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            pub(super) fn borrow_valmut(&mut self) -> NodeRef<marker::ValMut<'_>, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            pub(super) fn into_dying(self) -> NodeRef<marker::Dying, K, V, Type> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Leaf> {
            pub(super) unsafe fn push_with_handle<'b>(
                &mut self,
                key: K,
                val: V,
            ) -> Handle<NodeRef<marker::Mut<'b>, K, V, marker::Leaf>, marker::KV> {
                let len = self.len_mut();
                let idx = usize::from(*len);
                assert!(idx < CAPACITY);
                *len += 1;
                unsafe {
                    self.key_area_mut(idx).write(key);
                    self.val_area_mut(idx).write(val);
                    Handle::new_kv(
                        NodeRef { height: self.height, node: self.node, _marker: PhantomData },
                        idx,
                    )
                }
            }
            pub(super) fn push(&mut self, key: K, val: V) -> *mut V {
                unsafe { self.push_with_handle(key, val).into_val_mut() }
            }
        }
        impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
            pub(super) fn push(&mut self, key: K, val: V, edge: Root<K, V>) {
                assert!(edge.height == self.height - 1);
                let len = self.len_mut();
                let idx = usize::from(*len);
                assert!(idx < CAPACITY);
                *len += 1;
                unsafe {
                    self.key_area_mut(idx).write(key);
                    self.val_area_mut(idx).write(val);
                    self.edge_area_mut(idx + 1).write(edge.node);
                    Handle::new_edge(self.reborrow_mut(), idx + 1).correct_parent_link();
                }
            }
        }
        impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Leaf> {
            pub(super) fn forget_type(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
            pub(super) fn forget_type(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
            pub(super) fn force(
                self,
            ) -> ForceResult<
                NodeRef<BorrowType, K, V, marker::Leaf>,
                NodeRef<BorrowType, K, V, marker::Internal>,
            > {
                if self.height == 0 {
                    ForceResult::Leaf(NodeRef {
                        height: self.height,
                        node: self.node,
                        _marker: PhantomData,
                    })
                } else {
                    ForceResult::Internal(NodeRef {
                        height: self.height,
                        node: self.node,
                        _marker: PhantomData,
                    })
                }
            }
        }
        impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) unsafe fn cast_to_leaf_unchecked(
                self,
            ) -> NodeRef<marker::Mut<'a>, K, V, marker::Leaf> {
                debug_assert!(self.height == 0);
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
            unsafe fn cast_to_internal_unchecked(self) -> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
                debug_assert!(self.height > 0);
                NodeRef { height: self.height, node: self.node, _marker: PhantomData }
            }
        }
        pub(super) struct Handle<Node, Type> {
            node: Node,
            idx: usize,
            _marker: PhantomData<Type>,
        }
        impl<Node: Copy, Type> Copy for Handle<Node, Type> {}
        impl<Node: Copy, Type> Clone for Handle<Node, Type> {
            fn clone(&self) -> Self {
                *self
            }
        }
        impl<Node, Type> Handle<Node, Type> {
            pub(super) fn into_node(self) -> Node {
                self.node
            }
            pub(super) fn idx(&self) -> usize {
                self.idx
            }
        }
        impl<BorrowType, K, V, NodeType> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV> {
            pub(super) unsafe fn new_kv(node: NodeRef<BorrowType, K, V, NodeType>, idx: usize) -> Self {
                debug_assert!(idx < node.len());
                Handle { node, idx, _marker: PhantomData }
            }
            pub(super) fn left_edge(self) -> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
                unsafe { Handle::new_edge(self.node, self.idx) }
            }
            pub(super) fn right_edge(self) -> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
                unsafe { Handle::new_edge(self.node, self.idx + 1) }
            }
        }
        impl<BorrowType, K, V, NodeType, HandleType> PartialEq
            for Handle<NodeRef<BorrowType, K, V, NodeType>, HandleType>
        {
            fn eq(&self, other: &Self) -> bool {
                let Self { node, idx, _marker } = self;
                node.eq(&other.node) && *idx == other.idx
            }
        }
        impl<BorrowType, K, V, NodeType, HandleType>
            Handle<NodeRef<BorrowType, K, V, NodeType>, HandleType>
        {
            pub(super) fn reborrow(
                &self,
            ) -> Handle<NodeRef<marker::Immut<'_>, K, V, NodeType>, HandleType> {
                Handle { node: self.node.reborrow(), idx: self.idx, _marker: PhantomData }
            }
        }
        impl<'a, K, V, NodeType, HandleType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, HandleType> {
            pub(super) unsafe fn reborrow_mut(
                &mut self,
            ) -> Handle<NodeRef<marker::Mut<'_>, K, V, NodeType>, HandleType> {
                Handle { node: unsafe { self.node.reborrow_mut() }, idx: self.idx, _marker: PhantomData }
            }
            pub(super) fn dormant(
                &self,
            ) -> Handle<NodeRef<marker::DormantMut, K, V, NodeType>, HandleType> {
                Handle { node: self.node.dormant(), idx: self.idx, _marker: PhantomData }
            }
        }
        impl<K, V, NodeType, HandleType> Handle<NodeRef<marker::DormantMut, K, V, NodeType>, HandleType> {
            pub(super) unsafe fn awaken<'a>(
                self,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, HandleType> {
                Handle { node: unsafe { self.node.awaken() }, idx: self.idx, _marker: PhantomData }
            }
        }
        impl<BorrowType, K, V, NodeType> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
            pub(super) unsafe fn new_edge(node: NodeRef<BorrowType, K, V, NodeType>, idx: usize) -> Self {
                debug_assert!(idx <= node.len());
                Handle { node, idx, _marker: PhantomData }
            }
            pub(super) fn left_kv(
                self,
            ) -> Result<Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV>, Self> {
                if self.idx > 0 {
                    Ok(unsafe { Handle::new_kv(self.node, self.idx - 1) })
                } else {
                    Err(self)
                }
            }
            pub(super) fn right_kv(
                self,
            ) -> Result<Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV>, Self> {
                if self.idx < self.node.len() {
                    Ok(unsafe { Handle::new_kv(self.node, self.idx) })
                } else {
                    Err(self)
                }
            }
        }
        pub(super) enum LeftOrRight<T> {
            Left(T),
            Right(T),
        }
        fn splitpoint(edge_idx: usize) -> (usize, LeftOrRight<usize>) {
            debug_assert!(edge_idx <= CAPACITY);
            match edge_idx {
                0..EDGE_IDX_LEFT_OF_CENTER => (KV_IDX_CENTER - 1, LeftOrRight::Left(edge_idx)),
                EDGE_IDX_LEFT_OF_CENTER => (KV_IDX_CENTER, LeftOrRight::Left(edge_idx)),
                EDGE_IDX_RIGHT_OF_CENTER => (KV_IDX_CENTER, LeftOrRight::Right(0)),
                _ => (KV_IDX_CENTER + 1, LeftOrRight::Right(edge_idx - (KV_IDX_CENTER + 1 + 1))),
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
            unsafe fn insert_fit(
                mut self,
                key: K,
                val: V,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
                debug_assert!(self.node.len() < CAPACITY);
                let new_len = self.node.len() + 1;
                unsafe {
                    slice_insert(self.node.key_area_mut(..new_len), self.idx, key);
                    slice_insert(self.node.val_area_mut(..new_len), self.idx, val);
                    *self.node.len_mut() = new_len as u16;
                    Handle::new_kv(self.node, self.idx)
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
            fn insert<A: AllocatorClone>(
                self,
                key: K,
                val: V,
                alloc: A,
            ) -> (
                Option<SplitResult<'a, K, V, marker::Leaf>>,
                Handle<NodeRef<marker::DormantMut, K, V, marker::Leaf>, marker::KV>,
            ) {
                if self.node.len() < CAPACITY {
                    let handle = unsafe { self.insert_fit(key, val) };
                    (None, handle.dormant())
                } else {
                    let (middle_kv_idx, insertion) = splitpoint(self.idx);
                    let middle = unsafe { Handle::new_kv(self.node, middle_kv_idx) };
                    let mut result = middle.split(alloc);
                    let insertion_edge = match insertion {
                        LeftOrRight::Left(insert_idx) => unsafe {
                            Handle::new_edge(result.left.reborrow_mut(), insert_idx)
                        },
                        LeftOrRight::Right(insert_idx) => unsafe {
                            Handle::new_edge(result.right.borrow_mut(), insert_idx)
                        },
                    };
                    let handle = unsafe { insertion_edge.insert_fit(key, val).dormant() };
                    (Some(result), handle)
                }
            }
        }
        impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::Edge> {
            fn correct_parent_link(self) {
                let ptr = unsafe { NonNull::new_unchecked(NodeRef::as_internal_ptr(&self.node)) };
                let idx = self.idx;
                let mut child = self.descend();
                child.set_parent_link(ptr, idx);
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::Edge> {
            fn insert_fit(&mut self, key: K, val: V, edge: Root<K, V>) {
                debug_assert!(self.node.len() < CAPACITY);
                debug_assert!(edge.height == self.node.height - 1);
                let new_len = self.node.len() + 1;
                unsafe {
                    slice_insert(self.node.key_area_mut(..new_len), self.idx, key);
                    slice_insert(self.node.val_area_mut(..new_len), self.idx, val);
                    slice_insert(self.node.edge_area_mut(..new_len + 1), self.idx + 1, edge.node);
                    *self.node.len_mut() = new_len as u16;
                    self.node.correct_childrens_parent_links(self.idx + 1..new_len + 1);
                }
            }
            fn insert<A: AllocatorClone>(
                mut self,
                key: K,
                val: V,
                edge: Root<K, V>,
                alloc: A,
            ) -> Option<SplitResult<'a, K, V, marker::Internal>> {
                assert!(edge.height == self.node.height - 1);
                if self.node.len() < CAPACITY {
                    self.insert_fit(key, val, edge);
                    None
                } else {
                    let (middle_kv_idx, insertion) = splitpoint(self.idx);
                    let middle = unsafe { Handle::new_kv(self.node, middle_kv_idx) };
                    let mut result = middle.split(alloc);
                    let mut insertion_edge = match insertion {
                        LeftOrRight::Left(insert_idx) => unsafe {
                            Handle::new_edge(result.left.reborrow_mut(), insert_idx)
                        },
                        LeftOrRight::Right(insert_idx) => unsafe {
                            Handle::new_edge(result.right.borrow_mut(), insert_idx)
                        },
                    };
                    insertion_edge.insert_fit(key, val, edge);
                    Some(result)
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
            pub(super) fn insert_recursing<A: AllocatorClone>(
                self,
                key: K,
                value: V,
                alloc: A,
                split_root: impl FnOnce(SplitResult<'a, K, V, marker::LeafOrInternal>),
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
                let (mut split, handle) = match self.insert(key, value, alloc.clone()) {
                    (None, handle) => return unsafe { handle.awaken() },
                    (Some(split), handle) => (split.forget_node_type(), handle),
                };
                loop {
                    split = match split.left.ascend() {
                        Ok(parent) => {
                            match parent.insert(split.kv.0, split.kv.1, split.right, alloc.clone()) {
                                None => return unsafe { handle.awaken() },
                                Some(split) => split.forget_node_type(),
                            }
                        }
                        Err(root) => {
                            split_root(SplitResult { left: root, ..split });
                            return unsafe { handle.awaken() };
                        }
                    };
                }
            }
        }
        impl<BorrowType: marker::BorrowType, K, V>
            Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>
        {
            pub(super) fn descend(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
                const {
                    assert!(BorrowType::TRAVERSAL_PERMIT);
                }
                let parent_ptr = NodeRef::as_internal_ptr(&self.node);
                let node = unsafe { (*parent_ptr).edges.get_unchecked(self.idx).assume_init_read() };
                NodeRef { node, height: self.node.height - 1, _marker: PhantomData }
            }
        }
        impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Immut<'a>, K, V, NodeType>, marker::KV> {
            pub(super) fn into_kv(self) -> (&'a K, &'a V) {
                debug_assert!(self.idx < self.node.len());
                let leaf = self.node.into_leaf();
                let k = unsafe { leaf.keys.get_unchecked(self.idx).assume_init_ref() };
                let v = unsafe { leaf.vals.get_unchecked(self.idx).assume_init_ref() };
                (k, v)
            }
        }
        impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
            pub(super) fn key_mut(&mut self) -> &mut K {
                unsafe { self.node.key_area_mut(self.idx).assume_init_mut() }
            }
            pub(super) fn into_val_mut(self) -> &'a mut V {
                debug_assert!(self.idx < self.node.len());
                let leaf = self.node.into_leaf_mut();
                unsafe { leaf.vals.get_unchecked_mut(self.idx).assume_init_mut() }
            }
            pub(super) fn into_kv_mut(self) -> (&'a mut K, &'a mut V) {
                debug_assert!(self.idx < self.node.len());
                let leaf = self.node.into_leaf_mut();
                let k = unsafe { leaf.keys.get_unchecked_mut(self.idx).assume_init_mut() };
                let v = unsafe { leaf.vals.get_unchecked_mut(self.idx).assume_init_mut() };
                (k, v)
            }
        }
        impl<'a, K, V, NodeType> Handle<NodeRef<marker::ValMut<'a>, K, V, NodeType>, marker::KV> {
            pub(super) fn into_kv_valmut(self) -> (&'a K, &'a mut V) {
                unsafe { self.node.into_key_val_mut_at(self.idx) }
            }
        }
        impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
            pub(super) fn kv_mut(&mut self) -> (&mut K, &mut V) {
                debug_assert!(self.idx < self.node.len());
                unsafe {
                    let leaf = self.node.as_leaf_mut();
                    let key = leaf.keys.get_unchecked_mut(self.idx).assume_init_mut();
                    let val = leaf.vals.get_unchecked_mut(self.idx).assume_init_mut();
                    (key, val)
                }
            }
            pub(super) fn replace_kv(&mut self, k: K, v: V) -> (K, V) {
                let (key, val) = self.kv_mut();
                (mem::replace(key, k), mem::replace(val, v))
            }
        }
        impl<K, V, NodeType> Handle<NodeRef<marker::Dying, K, V, NodeType>, marker::KV> {
            pub(super) unsafe fn into_key_val(mut self) -> (K, V) {
                debug_assert!(self.idx < self.node.len());
                let leaf = self.node.as_leaf_dying();
                unsafe {
                    let key = leaf.keys.get_unchecked_mut(self.idx).assume_init_read();
                    let val = leaf.vals.get_unchecked_mut(self.idx).assume_init_read();
                    (key, val)
                }
            }
            #[inline]
            pub(super) unsafe fn drop_key_val(mut self) {
                struct Dropper<'a, T>(&'a mut MaybeUninit<T>);
                impl<T> Drop for Dropper<'_, T> {
                    #[inline]
                    fn drop(&mut self) {
                        unsafe {
                            self.0.assume_init_drop();
                        }
                    }
                }
                debug_assert!(self.idx < self.node.len());
                let leaf = self.node.as_leaf_dying();
                unsafe {
                    let key = leaf.keys.get_unchecked_mut(self.idx);
                    let val = leaf.vals.get_unchecked_mut(self.idx);
                    let _guard = Dropper(val);
                    key.assume_init_drop();
                }
            }
        }
        impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
            fn split_leaf_data(&mut self, new_node: &mut LeafNode<K, V>) -> (K, V) {
                debug_assert!(self.idx < self.node.len());
                let old_len = self.node.len();
                let new_len = old_len - self.idx - 1;
                new_node.len = new_len as u16;
                unsafe {
                    let k = self.node.key_area_mut(self.idx).assume_init_read();
                    let v = self.node.val_area_mut(self.idx).assume_init_read();
                    move_to_slice(
                        self.node.key_area_mut(self.idx + 1..old_len),
                        &mut new_node.keys[..new_len],
                    );
                    move_to_slice(
                        self.node.val_area_mut(self.idx + 1..old_len),
                        &mut new_node.vals[..new_len],
                    );
                    *self.node.len_mut() = self.idx as u16;
                    (k, v)
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
            pub(super) fn split<A: AllocatorClone>(
                mut self,
                alloc: A,
            ) -> SplitResult<'a, K, V, marker::Leaf> {
                let mut new_node = LeafNode::new(alloc);
                let kv = self.split_leaf_data(&mut new_node);
                let right = NodeRef::from_new_leaf(new_node);
                SplitResult { left: self.node, kv, right }
            }
            pub(super) fn remove(
                mut self,
            ) -> ((K, V), Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>) {
                let old_len = self.node.len();
                unsafe {
                    let k = slice_remove(self.node.key_area_mut(..old_len), self.idx);
                    let v = slice_remove(self.node.val_area_mut(..old_len), self.idx);
                    *self.node.len_mut() = (old_len - 1) as u16;
                    ((k, v), self.left_edge())
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
            pub(super) fn split<A: AllocatorClone>(
                mut self,
                alloc: A,
            ) -> SplitResult<'a, K, V, marker::Internal> {
                let old_len = self.node.len();
                unsafe {
                    let mut new_node = InternalNode::new(alloc);
                    let kv = self.split_leaf_data(&mut new_node.data);
                    let new_len = usize::from(new_node.data.len);
                    move_to_slice(
                        self.node.edge_area_mut(self.idx + 1..old_len + 1),
                        &mut new_node.edges[..new_len + 1],
                    );
                    let height = NonZero::new_unchecked(self.node.height);
                    let right = NodeRef::from_new_internal(new_node, height);
                    SplitResult { left: self.node, kv, right }
                }
            }
        }
        pub(super) struct BalancingContext<'a, K, V> {
            parent: Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV>,
            left_child: NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
            right_child: NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
        }
        impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
            pub(super) fn consider_for_balancing(self) -> BalancingContext<'a, K, V> {
                let self1 = unsafe { ptr::read(&self) };
                let self2 = unsafe { ptr::read(&self) };
                BalancingContext {
                    parent: self,
                    left_child: self1.left_edge().descend(),
                    right_child: self2.right_edge().descend(),
                }
            }
        }
        impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
            pub(super) fn choose_parent_kv(self) -> Result<LeftOrRight<BalancingContext<'a, K, V>>, Self> {
                match unsafe { ptr::read(&self) }.ascend() {
                    Ok(parent_edge) => match parent_edge.left_kv() {
                        Ok(left_parent_kv) => Ok(LeftOrRight::Left(BalancingContext {
                            parent: unsafe { ptr::read(&left_parent_kv) },
                            left_child: left_parent_kv.left_edge().descend(),
                            right_child: self,
                        })),
                        Err(parent_edge) => match parent_edge.right_kv() {
                            Ok(right_parent_kv) => Ok(LeftOrRight::Right(BalancingContext {
                                parent: unsafe { ptr::read(&right_parent_kv) },
                                left_child: self,
                                right_child: right_parent_kv.right_edge().descend(),
                            })),
                            Err(_) => unreachable!("empty internal node"),
                        },
                    },
                    Err(root) => Err(root),
                }
            }
        }
        impl<'a, K, V> BalancingContext<'a, K, V> {
            pub(super) fn left_child_len(&self) -> usize {
                self.left_child.len()
            }
            pub(super) fn right_child_len(&self) -> usize {
                self.right_child.len()
            }
            pub(super) fn into_left_child(self) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
                self.left_child
            }
            pub(super) fn into_right_child(self) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
                self.right_child
            }
            pub(super) fn can_merge(&self) -> bool {
                self.left_child.len() + 1 + self.right_child.len() <= CAPACITY
            }
        }
        impl<'a, K: 'a, V: 'a> BalancingContext<'a, K, V> {
            fn do_merge<
                F: FnOnce(
                    NodeRef<marker::Mut<'a>, K, V, marker::Internal>,
                    NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
                ) -> R,
                R,
                A: Allocator,
            >(
                self,
                result: F,
                alloc: A,
            ) -> R {
                let Handle { node: mut parent_node, idx: parent_idx, _marker } = self.parent;
                let old_parent_len = parent_node.len();
                let mut left_node = self.left_child;
                let old_left_len = left_node.len();
                let mut right_node = self.right_child;
                let right_len = right_node.len();
                let new_left_len = old_left_len + 1 + right_len;
                assert!(new_left_len <= CAPACITY);
                unsafe {
                    *left_node.len_mut() = new_left_len as u16;
                    let parent_key = slice_remove(parent_node.key_area_mut(..old_parent_len), parent_idx);
                    left_node.key_area_mut(old_left_len).write(parent_key);
                    move_to_slice(
                        right_node.key_area_mut(..right_len),
                        left_node.key_area_mut(old_left_len + 1..new_left_len),
                    );
                    let parent_val = slice_remove(parent_node.val_area_mut(..old_parent_len), parent_idx);
                    left_node.val_area_mut(old_left_len).write(parent_val);
                    move_to_slice(
                        right_node.val_area_mut(..right_len),
                        left_node.val_area_mut(old_left_len + 1..new_left_len),
                    );
                    slice_remove(parent_node.edge_area_mut(..old_parent_len + 1), parent_idx + 1);
                    parent_node.correct_childrens_parent_links(parent_idx + 1..old_parent_len);
                    *parent_node.len_mut() -= 1;
                    if parent_node.height > 1 {
                        let mut left_node = left_node.reborrow_mut().cast_to_internal_unchecked();
                        let mut right_node = right_node.cast_to_internal_unchecked();
                        move_to_slice(
                            right_node.edge_area_mut(..right_len + 1),
                            left_node.edge_area_mut(old_left_len + 1..new_left_len + 1),
                        );
                        left_node.correct_childrens_parent_links(old_left_len + 1..new_left_len + 1);
                        alloc.deallocate(right_node.node.cast(), Layout::new::<InternalNode<K, V>>());
                    } else {
                        alloc.deallocate(right_node.node.cast(), Layout::new::<LeafNode<K, V>>());
                    }
                }
                result(parent_node, left_node)
            }
            pub(super) fn merge_tracking_parent<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
                self.do_merge(|parent, _child| parent, alloc)
            }
            pub(super) fn merge_tracking_child<A: AllocatorClone>(
                self,
                alloc: A,
            ) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
                self.do_merge(|_parent, child| child, alloc)
            }
            pub(super) fn merge_tracking_child_edge<A: AllocatorClone>(
                self,
                track_edge_idx: LeftOrRight<usize>,
                alloc: A,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
                let old_left_len = self.left_child.len();
                let right_len = self.right_child.len();
                assert!(match track_edge_idx {
                    LeftOrRight::Left(idx) => idx <= old_left_len,
                    LeftOrRight::Right(idx) => idx <= right_len,
                });
                let child = self.merge_tracking_child(alloc);
                let new_idx = match track_edge_idx {
                    LeftOrRight::Left(idx) => idx,
                    LeftOrRight::Right(idx) => old_left_len + 1 + idx,
                };
                unsafe { Handle::new_edge(child, new_idx) }
            }
            pub(super) fn steal_left(
                mut self,
                track_right_edge_idx: usize,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
                self.bulk_steal_left(1);
                unsafe { Handle::new_edge(self.right_child, 1 + track_right_edge_idx) }
            }
            pub(super) fn steal_right(
                mut self,
                track_left_edge_idx: usize,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
                self.bulk_steal_right(1);
                unsafe { Handle::new_edge(self.left_child, track_left_edge_idx) }
            }
            pub(super) fn bulk_steal_left(&mut self, count: usize) {
                assert!(count > 0);
                unsafe {
                    let left_node = &mut self.left_child;
                    let old_left_len = left_node.len();
                    let right_node = &mut self.right_child;
                    let old_right_len = right_node.len();
                    assert!(old_right_len + count <= CAPACITY);
                    assert!(old_left_len >= count);
                    let new_left_len = old_left_len - count;
                    let new_right_len = old_right_len + count;
                    *left_node.len_mut() = new_left_len as u16;
                    *right_node.len_mut() = new_right_len as u16;
                    {
                        slice_shr(right_node.key_area_mut(..new_right_len), count);
                        slice_shr(right_node.val_area_mut(..new_right_len), count);
                        move_to_slice(
                            left_node.key_area_mut(new_left_len + 1..old_left_len),
                            right_node.key_area_mut(..count - 1),
                        );
                        move_to_slice(
                            left_node.val_area_mut(new_left_len + 1..old_left_len),
                            right_node.val_area_mut(..count - 1),
                        );
                        let k = left_node.key_area_mut(new_left_len).assume_init_read();
                        let v = left_node.val_area_mut(new_left_len).assume_init_read();
                        let (k, v) = self.parent.replace_kv(k, v);
                        right_node.key_area_mut(count - 1).write(k);
                        right_node.val_area_mut(count - 1).write(v);
                    }
                    match (left_node.reborrow_mut().force(), right_node.reborrow_mut().force()) {
                        (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                            slice_shr(right.edge_area_mut(..new_right_len + 1), count);
                            move_to_slice(
                                left.edge_area_mut(new_left_len + 1..old_left_len + 1),
                                right.edge_area_mut(..count),
                            );
                            right.correct_childrens_parent_links(0..new_right_len + 1);
                        }
                        (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                        _ => unreachable!(),
                    }
                }
            }
            pub(super) fn bulk_steal_right(&mut self, count: usize) {
                assert!(count > 0);
                unsafe {
                    let left_node = &mut self.left_child;
                    let old_left_len = left_node.len();
                    let right_node = &mut self.right_child;
                    let old_right_len = right_node.len();
                    assert!(old_left_len + count <= CAPACITY);
                    assert!(old_right_len >= count);
                    let new_left_len = old_left_len + count;
                    let new_right_len = old_right_len - count;
                    *left_node.len_mut() = new_left_len as u16;
                    *right_node.len_mut() = new_right_len as u16;
                    {
                        let k = right_node.key_area_mut(count - 1).assume_init_read();
                        let v = right_node.val_area_mut(count - 1).assume_init_read();
                        let (k, v) = self.parent.replace_kv(k, v);
                        left_node.key_area_mut(old_left_len).write(k);
                        left_node.val_area_mut(old_left_len).write(v);
                        move_to_slice(
                            right_node.key_area_mut(..count - 1),
                            left_node.key_area_mut(old_left_len + 1..new_left_len),
                        );
                        move_to_slice(
                            right_node.val_area_mut(..count - 1),
                            left_node.val_area_mut(old_left_len + 1..new_left_len),
                        );
                        slice_shl(right_node.key_area_mut(..old_right_len), count);
                        slice_shl(right_node.val_area_mut(..old_right_len), count);
                    }
                    match (left_node.reborrow_mut().force(), right_node.reborrow_mut().force()) {
                        (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                            move_to_slice(
                                right.edge_area_mut(..count),
                                left.edge_area_mut(old_left_len + 1..new_left_len + 1),
                            );
                            slice_shl(right.edge_area_mut(..old_right_len + 1), count);
                            left.correct_childrens_parent_links(old_left_len + 1..new_left_len + 1);
                            right.correct_childrens_parent_links(0..new_right_len + 1);
                        }
                        (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                        _ => unreachable!(),
                    }
                }
            }
        }
        impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
            pub(super) fn forget_node_type(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::Edge> {
                unsafe { Handle::new_edge(self.node.forget_type(), self.idx) }
            }
        }
        impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge> {
            pub(super) fn forget_node_type(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::Edge> {
                unsafe { Handle::new_edge(self.node.forget_type(), self.idx) }
            }
        }
        impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::KV> {
            pub(super) fn forget_node_type(
                self,
            ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV> {
                unsafe { Handle::new_kv(self.node.forget_type(), self.idx) }
            }
        }
        impl<BorrowType, K, V, Type> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, Type> {
            pub(super) fn force(
                self,
            ) -> ForceResult<
                Handle<NodeRef<BorrowType, K, V, marker::Leaf>, Type>,
                Handle<NodeRef<BorrowType, K, V, marker::Internal>, Type>,
            > {
                match self.node.force() {
                    ForceResult::Leaf(node) => {
                        ForceResult::Leaf(Handle { node, idx: self.idx, _marker: PhantomData })
                    }
                    ForceResult::Internal(node) => {
                        ForceResult::Internal(Handle { node, idx: self.idx, _marker: PhantomData })
                    }
                }
            }
        }
        impl<'a, K, V, Type> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, Type> {
            pub(super) unsafe fn cast_to_leaf_unchecked(
                self,
            ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, Type> {
                let node = unsafe { self.node.cast_to_leaf_unchecked() };
                Handle { node, idx: self.idx, _marker: PhantomData }
            }
        }
        impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
            pub(super) fn move_suffix(
                &mut self,
                right: &mut NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
            ) {
                unsafe {
                    let new_left_len = self.idx;
                    let mut left_node = self.reborrow_mut().into_node();
                    let old_left_len = left_node.len();
                    let new_right_len = old_left_len - new_left_len;
                    let mut right_node = right.reborrow_mut();
                    assert!(right_node.len() == 0);
                    assert!(left_node.height == right_node.height);
                    if new_right_len > 0 {
                        *left_node.len_mut() = new_left_len as u16;
                        *right_node.len_mut() = new_right_len as u16;
                        move_to_slice(
                            left_node.key_area_mut(new_left_len..old_left_len),
                            right_node.key_area_mut(..new_right_len),
                        );
                        move_to_slice(
                            left_node.val_area_mut(new_left_len..old_left_len),
                            right_node.val_area_mut(..new_right_len),
                        );
                        match (left_node.force(), right_node.force()) {
                            (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                                move_to_slice(
                                    left.edge_area_mut(new_left_len + 1..old_left_len + 1),
                                    right.edge_area_mut(1..new_right_len + 1),
                                );
                                right.correct_childrens_parent_links(1..new_right_len + 1);
                            }
                            (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
        pub(super) enum ForceResult<Leaf, Internal> {
            Leaf(Leaf),
            Internal(Internal),
        }
        pub(super) struct SplitResult<'a, K, V, NodeType> {
            pub left: NodeRef<marker::Mut<'a>, K, V, NodeType>,
            pub kv: (K, V),
            pub right: NodeRef<marker::Owned, K, V, NodeType>,
        }
        impl<'a, K, V> SplitResult<'a, K, V, marker::Leaf> {
            pub(super) fn forget_node_type(self) -> SplitResult<'a, K, V, marker::LeafOrInternal> {
                SplitResult { left: self.left.forget_type(), kv: self.kv, right: self.right.forget_type() }
            }
        }
        impl<'a, K, V> SplitResult<'a, K, V, marker::Internal> {
            pub(super) fn forget_node_type(self) -> SplitResult<'a, K, V, marker::LeafOrInternal> {
                SplitResult { left: self.left.forget_type(), kv: self.kv, right: self.right.forget_type() }
            }
        }
        pub(super) mod marker {
            use crate::marker::PhantomData;
            pub(crate) enum Leaf {}
            pub(crate) enum Internal {}
            pub(crate) enum LeafOrInternal {}
            pub(crate) enum Owned {}
            pub(crate) enum Dying {}
            pub(crate) enum DormantMut {}
            pub(crate) struct Immut<'a>(PhantomData<&'a ()>);
            pub(crate) struct Mut<'a>(PhantomData<&'a mut ()>);
            pub(crate) struct ValMut<'a>(PhantomData<&'a mut ()>);
            pub(crate) trait BorrowType {
                const TRAVERSAL_PERMIT: bool = true;
            }
            impl BorrowType for Owned {
                const TRAVERSAL_PERMIT: bool = false;
            }
            impl BorrowType for Dying {}
            impl<'a> BorrowType for Immut<'a> {}
            impl<'a> BorrowType for Mut<'a> {}
            impl<'a> BorrowType for ValMut<'a> {}
            impl BorrowType for DormantMut {}
            pub(crate) enum KV {}
            pub(crate) enum Edge {}
        }
        unsafe fn slice_insert<T>(slice: &mut [MaybeUninit<T>], idx: usize, val: T) {
            let len = slice.len();
            debug_assert!(len > idx);
            let slice_ptr = slice.as_mut_ptr();
            unsafe {
                if len > idx + 1 {
                    ptr::copy(slice_ptr.add(idx), slice_ptr.add(idx + 1), len - idx - 1);
                }
                (*slice_ptr.add(idx)).write(val);
            }
        }
        unsafe fn slice_remove<T>(slice: &mut [MaybeUninit<T>], idx: usize) -> T {
            let len = slice.len();
            debug_assert!(idx < len);
            let slice_ptr = slice.as_mut_ptr();
            unsafe {
                let ret = (*slice_ptr.add(idx)).assume_init_read();
                ptr::copy(slice_ptr.add(idx + 1), slice_ptr.add(idx), len - idx - 1);
                ret
            }
        }
        unsafe fn slice_shl<T>(slice: &mut [MaybeUninit<T>], distance: usize) {
            let slice_ptr = slice.as_mut_ptr();
            unsafe {
                ptr::copy(slice_ptr.add(distance), slice_ptr, slice.len() - distance);
            }
        }
        unsafe fn slice_shr<T>(slice: &mut [MaybeUninit<T>], distance: usize) {
            let slice_ptr = slice.as_mut_ptr();
            unsafe {
                ptr::copy(slice_ptr, slice_ptr.add(distance), slice.len() - distance);
            }
        }
        fn move_to_slice<T>(src: &mut [MaybeUninit<T>], dst: &mut [MaybeUninit<T>]) {
            assert!(src.len() == dst.len());
            unsafe {
                ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), src.len());
            }
        }
    }
    mod remove {
        use crate::alloc::AllocatorClone;
        use super::map::MIN_LEN;
        use super::node::ForceResult::*;
        use super::node::LeftOrRight::*;
        use super::node::{Handle, NodeRef, marker};
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::KV> {
            pub(super) fn remove_kv_tracking<F: FnOnce(), A: AllocatorClone>(
                self,
                handle_emptied_internal_root: F,
                alloc: A,
            ) -> ((K, V), Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>) {
                match self.force() {
                    Leaf(node) => node.remove_leaf_kv(handle_emptied_internal_root, alloc),
                    Internal(node) => node.remove_internal_kv(handle_emptied_internal_root, alloc),
                }
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
            fn remove_leaf_kv<F: FnOnce(), A: AllocatorClone>(
                self,
                handle_emptied_internal_root: F,
                alloc: A,
            ) -> ((K, V), Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>) {
                let (old_kv, mut pos) = self.remove();
                let len = pos.reborrow().into_node().len();
                if len < MIN_LEN {
                    let idx = pos.idx();
                    let new_pos = match pos.into_node().forget_type().choose_parent_kv() {
                        Ok(Left(left_parent_kv)) => {
                            debug_assert!(left_parent_kv.right_child_len() == MIN_LEN - 1);
                            if left_parent_kv.can_merge() {
                                left_parent_kv.merge_tracking_child_edge(Right(idx), alloc.clone())
                            } else {
                                debug_assert!(left_parent_kv.left_child_len() > MIN_LEN);
                                left_parent_kv.steal_left(idx)
                            }
                        }
                        Ok(Right(right_parent_kv)) => {
                            debug_assert!(right_parent_kv.left_child_len() == MIN_LEN - 1);
                            if right_parent_kv.can_merge() {
                                right_parent_kv.merge_tracking_child_edge(Left(idx), alloc.clone())
                            } else {
                                debug_assert!(right_parent_kv.right_child_len() > MIN_LEN);
                                right_parent_kv.steal_right(idx)
                            }
                        }
                        Err(pos) => unsafe { Handle::new_edge(pos, idx) },
                    };
                    pos = unsafe { new_pos.cast_to_leaf_unchecked() };
                    if let Ok(parent) = unsafe { pos.reborrow_mut() }.into_node().ascend() {
                        if !parent.into_node().forget_type().fix_node_and_affected_ancestors(alloc) {
                            handle_emptied_internal_root();
                        }
                    }
                }
                (old_kv, pos)
            }
        }
        impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
            fn remove_internal_kv<F: FnOnce(), A: AllocatorClone>(
                self,
                handle_emptied_internal_root: F,
                alloc: A,
            ) -> ((K, V), Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>) {
                let left_leaf_kv = self.left_edge().descend().last_leaf_edge().left_kv();
                let left_leaf_kv = unsafe { left_leaf_kv.ok().unwrap_unchecked() };
                let (left_kv, left_hole) = left_leaf_kv.remove_leaf_kv(handle_emptied_internal_root, alloc);
                let mut internal = unsafe { left_hole.next_kv().ok().unwrap_unchecked() };
                let old_kv = internal.replace_kv(left_kv.0, left_kv.1);
                let pos = internal.next_leaf_edge();
                (old_kv, pos)
            }
        }
    }
    mod search {
        use crate::borrow::Borrow;
        use crate::cmp::Ordering;
        use crate::ops::{Bound, RangeBounds};
        use SearchBound::*;
        use SearchResult::*;
        use super::node::ForceResult::*;
        use super::node::{Handle, NodeRef, marker};
        pub(super) enum SearchBound<T> {
            Included(T),
            Excluded(T),
            AllIncluded,
            AllExcluded,
        }
        impl<T> SearchBound<T> {
            pub(super) fn from_range(range_bound: Bound<T>) -> Self {
                match range_bound {
                    Bound::Included(t) => Included(t),
                    Bound::Excluded(t) => Excluded(t),
                    Bound::Unbounded => AllIncluded,
                }
            }
        }
        pub(super) fn validate_range<Q: ?Sized + Ord, V>(
            range: &impl RangeBounds<Q>,
        ) -> (Bound<&Q>, Bound<&Q>) {
            let is_set = <V as super::set_val::IsSetVal>::is_set_val();
            let (start, end) = (range.start_bound(), range.end_bound());
            match (start, end) {
                (Bound::Excluded(s), Bound::Excluded(e)) if s == e => {
                    if is_set {
                        panic!("range start and end are equal and excluded in BTreeSet")
                    } else {
                        panic!("range start and end are equal and excluded in BTreeMap")
                    }
                }
                (Bound::Included(s) | Bound::Excluded(s), Bound::Included(e) | Bound::Excluded(e))
                    if s > e =>
                {
                    if is_set {
                        panic!("range start is greater than range end in BTreeSet")
                    } else {
                        panic!("range start is greater than range end in BTreeMap")
                    }
                }
                _ => {}
            }
            (start, end)
        }
        pub(super) enum SearchResult<BorrowType, K, V, FoundType, GoDownType> {
            Found(Handle<NodeRef<BorrowType, K, V, FoundType>, marker::KV>),
            GoDown(Handle<NodeRef<BorrowType, K, V, GoDownType>, marker::Edge>),
        }
        pub(super) enum IndexResult {
            KV(usize),
            Edge(usize),
        }
        impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
            pub(super) fn search_tree<Q: ?Sized>(
                mut self,
                key: &Q,
            ) -> SearchResult<BorrowType, K, V, marker::LeafOrInternal, marker::Leaf>
            where
                Q: Ord,
                K: Borrow<Q>,
            {
                loop {
                    self = match self.search_node(key) {
                        Found(handle) => return Found(handle),
                        GoDown(handle) => match handle.force() {
                            Leaf(leaf) => return GoDown(leaf),
                            Internal(internal) => internal.descend(),
                        },
                    }
                }
            }
            pub(super) fn search_tree_for_bifurcation<'r, Q: ?Sized, R>(
                mut self,
                range: &'r R,
            ) -> Result<
                (
                    NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
                    usize,
                    usize,
                    SearchBound<&'r Q>,
                    SearchBound<&'r Q>,
                ),
                Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>,
            >
            where
                Q: Ord,
                K: Borrow<Q>,
                R: RangeBounds<Q>,
            {
                let (start, end) = validate_range::<Q, V>(range);
                let mut lower_bound = SearchBound::from_range(start);
                let mut upper_bound = SearchBound::from_range(end);
                loop {
                    let (lower_edge_idx, lower_child_bound) = self.find_lower_bound_index(lower_bound);
                    let (upper_edge_idx, upper_child_bound) =
                        unsafe { self.find_upper_bound_index(upper_bound, lower_edge_idx) };
                    if lower_edge_idx < upper_edge_idx {
                        return Ok((
                            self,
                            lower_edge_idx,
                            upper_edge_idx,
                            lower_child_bound,
                            upper_child_bound,
                        ));
                    }
                    debug_assert_eq!(lower_edge_idx, upper_edge_idx);
                    let common_edge = unsafe { Handle::new_edge(self, lower_edge_idx) };
                    match common_edge.force() {
                        Leaf(common_edge) => return Err(common_edge),
                        Internal(common_edge) => {
                            self = common_edge.descend();
                            lower_bound = lower_child_bound;
                            upper_bound = upper_child_bound;
                        }
                    }
                }
            }
            pub(super) fn find_lower_bound_edge<'r, Q>(
                self,
                bound: SearchBound<&'r Q>,
            ) -> (Handle<Self, marker::Edge>, SearchBound<&'r Q>)
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
            {
                let (edge_idx, bound) = self.find_lower_bound_index(bound);
                let edge = unsafe { Handle::new_edge(self, edge_idx) };
                (edge, bound)
            }
            pub(super) fn find_upper_bound_edge<'r, Q>(
                self,
                bound: SearchBound<&'r Q>,
            ) -> (Handle<Self, marker::Edge>, SearchBound<&'r Q>)
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
            {
                let (edge_idx, bound) = unsafe { self.find_upper_bound_index(bound, 0) };
                let edge = unsafe { Handle::new_edge(self, edge_idx) };
                (edge, bound)
            }
        }
        impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
            pub(super) fn search_node<Q: ?Sized>(
                self,
                key: &Q,
            ) -> SearchResult<BorrowType, K, V, Type, Type>
            where
                Q: Ord,
                K: Borrow<Q>,
            {
                match unsafe { self.find_key_index(key, 0) } {
                    IndexResult::KV(idx) => Found(unsafe { Handle::new_kv(self, idx) }),
                    IndexResult::Edge(idx) => GoDown(unsafe { Handle::new_edge(self, idx) }),
                }
            }
            unsafe fn find_key_index<Q: ?Sized>(&self, key: &Q, start_index: usize) -> IndexResult
            where
                Q: Ord,
                K: Borrow<Q>,
            {
                let node = self.reborrow();
                let keys = node.keys();
                debug_assert!(start_index <= keys.len());
                for (offset, k) in unsafe { keys.get_unchecked(start_index..) }.iter().enumerate() {
                    match key.cmp(k.borrow()) {
                        Ordering::Greater => {}
                        Ordering::Equal => return IndexResult::KV(start_index + offset),
                        Ordering::Less => return IndexResult::Edge(start_index + offset),
                    }
                }
                IndexResult::Edge(keys.len())
            }
            fn find_lower_bound_index<'r, Q>(
                &self,
                bound: SearchBound<&'r Q>,
            ) -> (usize, SearchBound<&'r Q>)
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
            {
                match bound {
                    Included(key) => match unsafe { self.find_key_index(key, 0) } {
                        IndexResult::KV(idx) => (idx, AllExcluded),
                        IndexResult::Edge(idx) => (idx, bound),
                    },
                    Excluded(key) => match unsafe { self.find_key_index(key, 0) } {
                        IndexResult::KV(idx) => (idx + 1, AllIncluded),
                        IndexResult::Edge(idx) => (idx, bound),
                    },
                    AllIncluded => (0, AllIncluded),
                    AllExcluded => (self.len(), AllExcluded),
                }
            }
            unsafe fn find_upper_bound_index<'r, Q>(
                &self,
                bound: SearchBound<&'r Q>,
                start_index: usize,
            ) -> (usize, SearchBound<&'r Q>)
            where
                Q: ?Sized + Ord,
                K: Borrow<Q>,
            {
                match bound {
                    Included(key) => match unsafe { self.find_key_index(key, start_index) } {
                        IndexResult::KV(idx) => (idx + 1, AllExcluded),
                        IndexResult::Edge(idx) => (idx, bound),
                    },
                    Excluded(key) => match unsafe { self.find_key_index(key, start_index) } {
                        IndexResult::KV(idx) => (idx, AllIncluded),
                        IndexResult::Edge(idx) => (idx, bound),
                    },
                    AllIncluded => (self.len(), AllIncluded),
                    AllExcluded => (start_index, AllExcluded),
                }
            }
        }
    }
    pub(super) mod set {
        use crate::borrow::Borrow;
        use crate::cmp::Ordering::{self, Equal, Greater, Less};
        use crate::cmp::{max, min};
        use crate::fmt::{self, Debug};
        use crate::hash::{Hash, Hasher};
        use crate::iter::{FusedIterator, Peekable, TrustedLen};
        use crate::mem::ManuallyDrop;
        use crate::ops::{BitAnd, BitOr, BitXor, Bound, RangeBounds, Sub};
        use super::map::{self, BTreeMap, Keys};
        use super::merge_iter::MergeIterInner;
        use super::set_val::SetValZST;
        use crate::alloc::{AllocatorClone, Global};
        use crate::vec::Vec;
        mod entry {
            use crate::fmt::{self, Debug};
            use Entry::*;
            use super::{SetValZST, map};
            use crate::alloc::{AllocatorClone, Global};
            pub enum Entry<
                'a,
                T,
            A: AllocatorClone = Global,
            > {
                Occupied(OccupiedEntry<'a, T, A>),
                Vacant(VacantEntry<'a, T, A>),
            }
            impl<T: Debug + Ord, A: AllocatorClone> Debug for Entry<'_, T, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    match *self {
                        Vacant(ref v) => f.debug_tuple("Entry").field(v).finish(),
                        Occupied(ref o) => f.debug_tuple("Entry").field(o).finish(),
                    }
                }
            }
            pub struct OccupiedEntry<
                'a,
                T,
            A: AllocatorClone = Global,
            > {
                pub(super) inner: map::OccupiedEntry<'a, T, SetValZST, A>,
            }
            impl<T: Debug + Ord, A: AllocatorClone> Debug for OccupiedEntry<'_, T, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct("OccupiedEntry").field("value", self.get()).finish()
                }
            }
            pub struct VacantEntry<
                'a,
                T,
            A: AllocatorClone = Global,
            > {
                pub(super) inner: map::VacantEntry<'a, T, SetValZST, A>,
            }
            impl<T: Debug + Ord, A: AllocatorClone> Debug for VacantEntry<'_, T, A> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_tuple("VacantEntry").field(self.get()).finish()
                }
            }
            impl<'a, T: Ord, A: AllocatorClone> Entry<'a, T, A> {
                #[inline]
                pub fn insert(self) -> OccupiedEntry<'a, T, A> {
                    match self {
                        Occupied(entry) => entry,
                        Vacant(entry) => entry.insert_entry(),
                    }
                }
                #[inline]
                pub fn or_insert(self) {
                    if let Vacant(entry) = self {
                        entry.insert();
                    }
                }
                #[inline]
                pub fn get(&self) -> &T {
                    match *self {
                        Occupied(ref entry) => entry.get(),
                        Vacant(ref entry) => entry.get(),
                    }
                }
            }
            impl<'a, T: Ord, A: AllocatorClone> OccupiedEntry<'a, T, A> {
                #[inline]
                pub fn get(&self) -> &T {
                    self.inner.key()
                }
                #[inline]
                pub fn remove(self) -> T {
                    self.inner.remove_entry().0
                }
            }
            impl<'a, T: Ord, A: AllocatorClone> VacantEntry<'a, T, A> {
                #[inline]
                pub fn get(&self) -> &T {
                    self.inner.key()
                }
                #[inline]
                pub fn into_value(self) -> T {
                    self.inner.into_key()
                }
                #[inline]
                pub fn insert(self) {
                    self.inner.insert(SetValZST);
                }
                #[inline]
                fn insert_entry(self) -> OccupiedEntry<'a, T, A> {
                    OccupiedEntry { inner: self.inner.insert_entry(SetValZST) }
                }
            }
        }
        pub use self::entry::{Entry, OccupiedEntry, VacantEntry};
        pub struct BTreeSet<
            T,
        A: AllocatorClone = Global,
        > {
            map: BTreeMap<T, SetValZST, A>,
        }
        impl<T: Hash, A: AllocatorClone> Hash for BTreeSet<T, A> {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.map.hash(state)
            }
        }
        impl<T: PartialEq, A: AllocatorClone> PartialEq for BTreeSet<T, A> {
            fn eq(&self, other: &BTreeSet<T, A>) -> bool {
                self.map.eq(&other.map)
            }
        }
        impl<T: Eq, A: AllocatorClone> Eq for BTreeSet<T, A> {}
        impl<T: PartialOrd, A: AllocatorClone> PartialOrd for BTreeSet<T, A> {
            fn partial_cmp(&self, other: &BTreeSet<T, A>) -> Option<Ordering> {
                self.map.partial_cmp(&other.map)
            }
        }
        impl<T: Ord, A: AllocatorClone> Ord for BTreeSet<T, A> {
            fn cmp(&self, other: &BTreeSet<T, A>) -> Ordering {
                self.map.cmp(&other.map)
            }
        }
        impl<T: Clone, A: AllocatorClone> Clone for BTreeSet<T, A> {
            fn clone(&self) -> Self {
                BTreeSet { map: self.map.clone() }
            }
            fn clone_from(&mut self, source: &Self) {
                self.map.clone_from(&source.map);
            }
        }
        pub struct Iter<'a, T: 'a> {
            iter: Keys<'a, T, SetValZST>,
        }
        impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Iter").field(&self.iter).finish()
            }
        }
        #[derive(Debug)]
        pub struct IntoIter<
            T,
        A: AllocatorClone = Global,
        > {
            iter: super::map::IntoIter<T, SetValZST, A>,
        }
        #[derive(Debug)]
        pub struct Range<'a, T: 'a> {
            iter: super::map::Range<'a, T, SetValZST>,
        }
        pub struct Difference<
            'a,
            T: 'a,
        A: AllocatorClone = Global,
        > {
            inner: DifferenceInner<'a, T, A>,
        }
        enum DifferenceInner<'a, T: 'a, A: AllocatorClone> {
            Stitch {
                self_iter: Iter<'a, T>,
                other_iter: Peekable<Iter<'a, T>>,
            },
            Search {
                self_iter: Iter<'a, T>,
                other_set: &'a BTreeSet<T, A>,
            },
            Iterate(Iter<'a, T>),
        }
        impl<T: Debug, A: AllocatorClone> Debug for DifferenceInner<'_, T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    DifferenceInner::Stitch { self_iter, other_iter } => f
                        .debug_struct("Stitch")
                        .field("self_iter", self_iter)
                        .field("other_iter", other_iter)
                        .finish(),
                    DifferenceInner::Search { self_iter, other_set } => f
                        .debug_struct("Search")
                        .field("self_iter", self_iter)
                        .field("other_iter", other_set)
                        .finish(),
                    DifferenceInner::Iterate(x) => f.debug_tuple("Iterate").field(x).finish(),
                }
            }
        }
        impl<T: fmt::Debug, A: AllocatorClone> fmt::Debug for Difference<'_, T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Difference").field(&self.inner).finish()
            }
        }
        pub struct SymmetricDifference<'a, T: 'a>(MergeIterInner<Iter<'a, T>>);
        impl<T: fmt::Debug> fmt::Debug for SymmetricDifference<'_, T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("SymmetricDifference").field(&self.0).finish()
            }
        }
        pub struct Intersection<
            'a,
            T: 'a,
        A: AllocatorClone = Global,
        > {
            inner: IntersectionInner<'a, T, A>,
        }
        enum IntersectionInner<'a, T: 'a, A: AllocatorClone> {
            Stitch {
                a: Iter<'a, T>,
                b: Iter<'a, T>,
            },
            Search {
                small_iter: Iter<'a, T>,
                large_set: &'a BTreeSet<T, A>,
            },
            Answer(Option<&'a T>),
        }
        impl<T: Debug, A: AllocatorClone> Debug for IntersectionInner<'_, T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    IntersectionInner::Stitch { a, b } => {
                        f.debug_struct("Stitch").field("a", a).field("b", b).finish()
                    }
                    IntersectionInner::Search { small_iter, large_set } => f
                        .debug_struct("Search")
                        .field("small_iter", small_iter)
                        .field("large_set", large_set)
                        .finish(),
                    IntersectionInner::Answer(x) => f.debug_tuple("Answer").field(x).finish(),
                }
            }
        }
        impl<T: Debug, A: AllocatorClone> Debug for Intersection<'_, T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Intersection").field(&self.inner).finish()
            }
        }
        pub struct Union<'a, T: 'a>(MergeIterInner<Iter<'a, T>>);
        impl<T: fmt::Debug> fmt::Debug for Union<'_, T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Union").field(&self.0).finish()
            }
        }
        const ITER_PERFORMANCE_TIPPING_SIZE_DIFF: usize = 16;
        impl<T> BTreeSet<T> {
            pub const fn new() -> BTreeSet<T> {
                BTreeSet { map: BTreeMap::new() }
            }
        }
        impl<T, A: AllocatorClone> BTreeSet<T, A> {
            pub const fn new_in(alloc: A) -> BTreeSet<T, A> {
                BTreeSet { map: BTreeMap::new_in(alloc) }
            }
            #[inline]
            pub fn allocator(&self) -> &A {
                self.map.allocator()
            }
            pub fn range<K: ?Sized, R>(&self, range: R) -> Range<'_, T>
            where
                K: Ord,
                T: Borrow<K> + Ord,
                R: RangeBounds<K>,
            {
                Range { iter: self.map.range(range) }
            }
            pub fn difference<'a>(&'a self, other: &'a BTreeSet<T, A>) -> Difference<'a, T, A>
            where
                T: Ord,
            {
                if let Some(self_min) = self.first()
                    && let Some(self_max) = self.last()
                    && let Some(other_min) = other.first()
                    && let Some(other_max) = other.last()
                {
                    Difference {
                        inner: match (self_min.cmp(other_max), self_max.cmp(other_min)) {
                            (Greater, _) | (_, Less) => DifferenceInner::Iterate(self.iter()),
                            (Equal, _) => {
                                let mut self_iter = self.iter();
                                self_iter.next();
                                DifferenceInner::Iterate(self_iter)
                            }
                            (_, Equal) => {
                                let mut self_iter = self.iter();
                                self_iter.next_back();
                                DifferenceInner::Iterate(self_iter)
                            }
                            _ if self.len() <= other.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF => {
                                DifferenceInner::Search { self_iter: self.iter(), other_set: other }
                            }
                            _ => DifferenceInner::Stitch {
                                self_iter: self.iter(),
                                other_iter: other.iter().peekable(),
                            },
                        },
                    }
                } else {
                    Difference { inner: DifferenceInner::Iterate(self.iter()) }
                }
            }
            pub fn symmetric_difference<'a>(
                &'a self,
                other: &'a BTreeSet<T, A>,
            ) -> SymmetricDifference<'a, T>
            where
                T: Ord,
            {
                SymmetricDifference(MergeIterInner::new(self.iter(), other.iter()))
            }
            pub fn intersection<'a>(&'a self, other: &'a BTreeSet<T, A>) -> Intersection<'a, T, A>
            where
                T: Ord,
            {
                if let Some(self_min) = self.first()
                    && let Some(self_max) = self.last()
                    && let Some(other_min) = other.first()
                    && let Some(other_max) = other.last()
                {
                    Intersection {
                        inner: match (self_min.cmp(other_max), self_max.cmp(other_min)) {
                            (Greater, _) | (_, Less) => IntersectionInner::Answer(None),
                            (Equal, _) => IntersectionInner::Answer(Some(self_min)),
                            (_, Equal) => IntersectionInner::Answer(Some(self_max)),
                            _ if self.len() <= other.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF => {
                                IntersectionInner::Search { small_iter: self.iter(), large_set: other }
                            }
                            _ if other.len() <= self.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF => {
                                IntersectionInner::Search { small_iter: other.iter(), large_set: self }
                            }
                            _ => IntersectionInner::Stitch { a: self.iter(), b: other.iter() },
                        },
                    }
                } else {
                    Intersection { inner: IntersectionInner::Answer(None) }
                }
            }
            pub fn union<'a>(&'a self, other: &'a BTreeSet<T, A>) -> Union<'a, T>
            where
                T: Ord,
            {
                Union(MergeIterInner::new(self.iter(), other.iter()))
            }
            pub fn clear(&mut self)
            where
                A: Clone,
            {
                self.map.clear()
            }
            pub fn contains<Q: ?Sized>(&self, value: &Q) -> bool
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.map.contains_key(value)
            }
            pub fn get<Q: ?Sized>(&self, value: &Q) -> Option<&T>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.map.get_key_value(value).map(|(k, _)| k)
            }
            pub fn is_disjoint(&self, other: &BTreeSet<T, A>) -> bool
            where
                T: Ord,
            {
                self.intersection(other).next().is_none()
            }
            pub fn is_subset(&self, other: &BTreeSet<T, A>) -> bool
            where
                T: Ord,
            {
                if self.len() > other.len() {
                    return false;
                }
                let (Some(self_min), Some(self_max)) = (self.first(), self.last()) else {
                    return true;
                };
                let (Some(other_min), Some(other_max)) = (other.first(), other.last()) else {
                    return false;
                };
                let mut self_iter = self.iter();
                match self_min.cmp(other_min) {
                    Less => return false,
                    Equal => {
                        self_iter.next();
                    }
                    Greater => {}
                };
                match self_max.cmp(other_max) {
                    Greater => return false,
                    Equal => {
                        self_iter.next_back();
                    }
                    Less => {}
                };
                if self_iter.len() <= other.len() / ITER_PERFORMANCE_TIPPING_SIZE_DIFF {
                    self_iter.all(|e| other.contains(e))
                } else {
                    let mut other_iter = other.iter();
                    {
                        other_iter.next();
                        other_iter.next_back();
                    }
                    self_iter.all(|self1| {
                        while let Some(other1) = other_iter.next() {
                            match other1.cmp(self1) {
                                Less => continue,
                                Equal => return true,
                                Greater => return false,
                            }
                        }
                        false
                    })
                }
            }
            pub fn is_superset(&self, other: &BTreeSet<T, A>) -> bool
            where
                T: Ord,
            {
                other.is_subset(self)
            }
            pub fn first(&self) -> Option<&T>
            where
                T: Ord,
            {
                self.map.first_key_value().map(|(k, _)| k)
            }
            pub fn last(&self) -> Option<&T>
            where
                T: Ord,
            {
                self.map.last_key_value().map(|(k, _)| k)
            }
            pub fn pop_first(&mut self) -> Option<T>
            where
                T: Ord,
            {
                self.map.pop_first().map(|kv| kv.0)
            }
            pub fn pop_last(&mut self) -> Option<T>
            where
                T: Ord,
            {
                self.map.pop_last().map(|kv| kv.0)
            }
            pub fn insert(&mut self, value: T) -> bool
            where
                T: Ord,
            {
                self.map.insert(value, SetValZST).is_none()
            }
            pub fn replace(&mut self, value: T) -> Option<T>
            where
                T: Ord,
            {
                self.map.replace(value)
            }
            #[inline]
            pub fn get_or_insert(&mut self, value: T) -> &T
            where
                T: Ord,
            {
                self.map.entry(value).insert_entry(SetValZST).into_key()
            }
            #[inline]
            pub fn get_or_insert_with<Q: ?Sized, F>(&mut self, value: &Q, f: F) -> &T
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
                F: FnOnce(&Q) -> T,
            {
                self.map.get_or_insert_with(value, f)
            }
            #[inline]
            pub fn entry(&mut self, value: T) -> Entry<'_, T, A>
            where
                T: Ord,
            {
                match self.map.entry(value) {
                    map::Entry::Occupied(entry) => Entry::Occupied(OccupiedEntry { inner: entry }),
                    map::Entry::Vacant(entry) => Entry::Vacant(VacantEntry { inner: entry }),
                }
            }
            pub fn remove<Q: ?Sized>(&mut self, value: &Q) -> bool
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.map.remove(value).is_some()
            }
            pub fn take<Q: ?Sized>(&mut self, value: &Q) -> Option<T>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                self.map.remove_entry(value).map(|(k, _)| k)
            }
            pub fn retain<F>(&mut self, mut f: F)
            where
                T: Ord,
                F: FnMut(&T) -> bool,
            {
                self.extract_if(.., |v| !f(v)).for_each(drop);
            }
            pub fn append(&mut self, other: &mut Self)
            where
                T: Ord,
                A: Clone,
            {
                self.map.append(&mut other.map);
            }
            pub fn split_off<Q: ?Sized + Ord>(&mut self, value: &Q) -> Self
            where
                T: Borrow<Q> + Ord,
                A: Clone,
            {
                BTreeSet { map: self.map.split_off(value) }
            }
            pub fn extract_if<F, R>(&mut self, range: R, pred: F) -> ExtractIf<'_, T, R, F, A>
            where
                T: Ord,
                R: RangeBounds<T>,
                F: FnMut(&T) -> bool,
            {
                let (inner, alloc) = self.map.extract_if_inner(range);
                ExtractIf { pred, inner, alloc }
            }
            pub fn iter(&self) -> Iter<'_, T> {
                Iter { iter: self.map.keys() }
            }
            pub const fn len(&self) -> usize {
                self.map.len()
            }
            pub const fn is_empty(&self) -> bool {
                self.len() == 0
            }
            pub fn lower_bound<Q: ?Sized>(&self, bound: Bound<&Q>) -> Cursor<'_, T>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                Cursor { inner: self.map.lower_bound(bound) }
            }
            pub fn lower_bound_mut<Q: ?Sized>(&mut self, bound: Bound<&Q>) -> CursorMut<'_, T, A>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                CursorMut { inner: self.map.lower_bound_mut(bound) }
            }
            pub fn upper_bound<Q: ?Sized>(&self, bound: Bound<&Q>) -> Cursor<'_, T>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                Cursor { inner: self.map.upper_bound(bound) }
            }
            pub fn upper_bound_mut<Q: ?Sized>(&mut self, bound: Bound<&Q>) -> CursorMut<'_, T, A>
            where
                T: Borrow<Q> + Ord,
                Q: Ord,
            {
                CursorMut { inner: self.map.upper_bound_mut(bound) }
            }
        }
        impl<T: Ord> FromIterator<T> for BTreeSet<T> {
            fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BTreeSet<T> {
                let mut inputs: Vec<_> = iter.into_iter().collect();
                if inputs.is_empty() {
                    return BTreeSet::new();
                }
                inputs.sort();
                BTreeSet::from_sorted_iter(inputs.into_iter(), Global)
            }
        }
        impl<T: Ord, A: AllocatorClone> BTreeSet<T, A> {
            fn from_sorted_iter<I: Iterator<Item = T>>(iter: I, alloc: A) -> BTreeSet<T, A> {
                let iter = iter.map(|k| (k, SetValZST));
                let map = BTreeMap::bulk_build_from_sorted_iter(iter, alloc);
                BTreeSet { map }
            }
        }
        impl<T: Ord, const N: usize> From<[T; N]> for BTreeSet<T> {
            fn from(mut arr: [T; N]) -> Self {
                if N == 0 {
                    return BTreeSet::new();
                }
                arr.sort();
                BTreeSet::from_sorted_iter(IntoIterator::into_iter(arr), Global)
            }
        }
        impl<T, A: AllocatorClone> IntoIterator for BTreeSet<T, A> {
            type Item = T;
            type IntoIter = IntoIter<T, A>;
            fn into_iter(self) -> IntoIter<T, A> {
                IntoIter { iter: self.map.into_iter() }
            }
        }
        impl<'a, T, A: AllocatorClone> IntoIterator for &'a BTreeSet<T, A> {
            type Item = &'a T;
            type IntoIter = Iter<'a, T>;
            fn into_iter(self) -> Iter<'a, T> {
                self.iter()
            }
        }
        pub struct ExtractIf<
            'a,
            T,
            R,
            F,
        A: AllocatorClone = Global,
        > {
            pred: F,
            inner: super::map::ExtractIfInner<'a, T, SetValZST, R>,
            alloc: A,
        }
        impl<T, R, F, A> fmt::Debug for ExtractIf<'_, T, R, F, A>
        where
            T: fmt::Debug,
            A: AllocatorClone,
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct("ExtractIf")
                    .field("peek", &self.inner.peek().map(|(k, _)| k))
                    .finish_non_exhaustive()
            }
        }
        impl<T, R, F, A: AllocatorClone> Iterator for ExtractIf<'_, T, R, F, A>
        where
            T: PartialOrd,
            R: RangeBounds<T>,
            F: FnMut(&T) -> bool,
        {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                let pred = &mut self.pred;
                let mut mapped_pred = |k: &T, _v: &mut SetValZST| pred(k);
                self.inner.next(&mut mapped_pred, self.alloc.clone()).map(|(k, _)| k)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.inner.size_hint()
            }
        }
        impl<T, R, F, A: AllocatorClone> FusedIterator for ExtractIf<'_, T, R, F, A>
        where
            T: PartialOrd,
            R: RangeBounds<T>,
            F: FnMut(&T) -> bool,
        {
        }
        impl<T: Ord, A: AllocatorClone> Extend<T> for BTreeSet<T, A> {
            #[inline]
            fn extend<Iter: IntoIterator<Item = T>>(&mut self, iter: Iter) {
                iter.into_iter().for_each(move |elem| {
                    self.insert(elem);
                });
            }
            #[inline]
            fn extend_one(&mut self, elem: T) {
                self.insert(elem);
            }
        }
        impl<'a, T: 'a + Ord + Copy, A: AllocatorClone> Extend<&'a T> for BTreeSet<T, A> {
            fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
                self.extend(iter.into_iter().cloned());
            }
            #[inline]
            fn extend_one(&mut self, &elem: &'a T) {
                self.insert(elem);
            }
        }
        impl<T> Default for BTreeSet<T> {
            fn default() -> BTreeSet<T> {
                BTreeSet::new()
            }
        }
        impl<T: Ord + Clone, A: AllocatorClone> Sub<&BTreeSet<T, A>> for &BTreeSet<T, A> {
            type Output = BTreeSet<T, A>;
            fn sub(self, rhs: &BTreeSet<T, A>) -> BTreeSet<T, A> {
                BTreeSet::from_sorted_iter(
                    self.difference(rhs).cloned(),
                    ManuallyDrop::into_inner(self.map.alloc.clone()),
                )
            }
        }
        impl<T: Ord + Clone, A: AllocatorClone> BitXor<&BTreeSet<T, A>> for &BTreeSet<T, A> {
            type Output = BTreeSet<T, A>;
            fn bitxor(self, rhs: &BTreeSet<T, A>) -> BTreeSet<T, A> {
                BTreeSet::from_sorted_iter(
                    self.symmetric_difference(rhs).cloned(),
                    ManuallyDrop::into_inner(self.map.alloc.clone()),
                )
            }
        }
        impl<T: Ord + Clone, A: AllocatorClone> BitAnd<&BTreeSet<T, A>> for &BTreeSet<T, A> {
            type Output = BTreeSet<T, A>;
            fn bitand(self, rhs: &BTreeSet<T, A>) -> BTreeSet<T, A> {
                BTreeSet::from_sorted_iter(
                    self.intersection(rhs).cloned(),
                    ManuallyDrop::into_inner(self.map.alloc.clone()),
                )
            }
        }
        impl<T: Ord + Clone, A: AllocatorClone> BitOr<&BTreeSet<T, A>> for &BTreeSet<T, A> {
            type Output = BTreeSet<T, A>;
            fn bitor(self, rhs: &BTreeSet<T, A>) -> BTreeSet<T, A> {
                BTreeSet::from_sorted_iter(
                    self.union(rhs).cloned(),
                    ManuallyDrop::into_inner(self.map.alloc.clone()),
                )
            }
        }
        impl<T: Debug, A: AllocatorClone> Debug for BTreeSet<T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_set().entries(self.iter()).finish()
            }
        }
        impl<T> Clone for Iter<'_, T> {
            fn clone(&self) -> Self {
                Iter { iter: self.iter.clone() }
            }
        }
        impl<'a, T> Iterator for Iter<'a, T> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                self.iter.next()
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.iter.size_hint()
            }
            fn last(mut self) -> Option<&'a T> {
                self.next_back()
            }
            fn min(mut self) -> Option<&'a T>
            where
                &'a T: Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<&'a T>
            where
                &'a T: Ord,
            {
                self.next_back()
            }
        }
        impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
            fn next_back(&mut self) -> Option<&'a T> {
                self.iter.next_back()
            }
        }
        impl<T> ExactSizeIterator for Iter<'_, T> {
            fn len(&self) -> usize {
                self.iter.len()
            }
        }
        unsafe impl<T> TrustedLen for Iter<'_, T> {}
        impl<T> FusedIterator for Iter<'_, T> {}
        impl<T, A: AllocatorClone> Iterator for IntoIter<T, A> {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                self.iter.next().map(|(k, _)| k)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.iter.size_hint()
            }
        }
        impl<T> Default for Iter<'_, T> {
            fn default() -> Self {
                Iter { iter: Default::default() }
            }
        }
        impl<T, A: AllocatorClone> DoubleEndedIterator for IntoIter<T, A> {
            fn next_back(&mut self) -> Option<T> {
                self.iter.next_back().map(|(k, _)| k)
            }
        }
        impl<T, A: AllocatorClone> ExactSizeIterator for IntoIter<T, A> {
            fn len(&self) -> usize {
                self.iter.len()
            }
        }
        unsafe impl<T, A: AllocatorClone> TrustedLen for IntoIter<T, A> {}
        impl<T, A: AllocatorClone> FusedIterator for IntoIter<T, A> {}
        impl<T, A> Default for IntoIter<T, A>
        where
            A: AllocatorClone + Default,
        {
            fn default() -> Self {
                IntoIter { iter: Default::default() }
            }
        }
        impl<T> Clone for Range<'_, T> {
            fn clone(&self) -> Self {
                Range { iter: self.iter.clone() }
            }
        }
        impl<'a, T> Iterator for Range<'a, T> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                self.iter.next().map(|(k, _)| k)
            }
            fn last(mut self) -> Option<&'a T> {
                self.next_back()
            }
            fn min(mut self) -> Option<&'a T>
            where
                &'a T: Ord,
            {
                self.next()
            }
            fn max(mut self) -> Option<&'a T>
            where
                &'a T: Ord,
            {
                self.next_back()
            }
        }
        impl<'a, T> DoubleEndedIterator for Range<'a, T> {
            fn next_back(&mut self) -> Option<&'a T> {
                self.iter.next_back().map(|(k, _)| k)
            }
        }
        impl<T> FusedIterator for Range<'_, T> {}
        impl<T> Default for Range<'_, T> {
            fn default() -> Self {
                Range { iter: Default::default() }
            }
        }
        impl<T, A: AllocatorClone> Clone for Difference<'_, T, A> {
            fn clone(&self) -> Self {
                Difference {
                    inner: match &self.inner {
                        DifferenceInner::Stitch { self_iter, other_iter } => DifferenceInner::Stitch {
                            self_iter: self_iter.clone(),
                            other_iter: other_iter.clone(),
                        },
                        DifferenceInner::Search { self_iter, other_set } => {
                            DifferenceInner::Search { self_iter: self_iter.clone(), other_set }
                        }
                        DifferenceInner::Iterate(iter) => DifferenceInner::Iterate(iter.clone()),
                    },
                }
            }
        }
        impl<'a, T: Ord, A: AllocatorClone> Iterator for Difference<'a, T, A> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                match &mut self.inner {
                    DifferenceInner::Stitch { self_iter, other_iter } => {
                        let mut self_next = self_iter.next()?;
                        loop {
                            match other_iter.peek().map_or(Less, |other_next| self_next.cmp(other_next)) {
                                Less => return Some(self_next),
                                Equal => {
                                    self_next = self_iter.next()?;
                                    other_iter.next();
                                }
                                Greater => {
                                    other_iter.next();
                                }
                            }
                        }
                    }
                    DifferenceInner::Search { self_iter, other_set } => loop {
                        let self_next = self_iter.next()?;
                        if !other_set.contains(self_next) {
                            return Some(self_next);
                        }
                    },
                    DifferenceInner::Iterate(iter) => iter.next(),
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let (self_len, other_len) = match &self.inner {
                    DifferenceInner::Stitch { self_iter, other_iter } => {
                        (self_iter.len(), other_iter.len())
                    }
                    DifferenceInner::Search { self_iter, other_set } => (self_iter.len(), other_set.len()),
                    DifferenceInner::Iterate(iter) => (iter.len(), 0),
                };
                (self_len.saturating_sub(other_len), Some(self_len))
            }
            fn min(mut self) -> Option<&'a T> {
                self.next()
            }
        }
        impl<T: Ord, A: AllocatorClone> FusedIterator for Difference<'_, T, A> {}
        impl<T> Clone for SymmetricDifference<'_, T> {
            fn clone(&self) -> Self {
                SymmetricDifference(self.0.clone())
            }
        }
        impl<'a, T: Ord> Iterator for SymmetricDifference<'a, T> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                loop {
                    let (a_next, b_next) = self.0.nexts(Self::Item::cmp);
                    if a_next.and(b_next).is_none() {
                        return a_next.or(b_next);
                    }
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let (a_len, b_len) = self.0.lens();
                (0, Some(a_len + b_len))
            }
            fn min(mut self) -> Option<&'a T> {
                self.next()
            }
        }
        impl<T: Ord> FusedIterator for SymmetricDifference<'_, T> {}
        impl<T, A: AllocatorClone> Clone for Intersection<'_, T, A> {
            fn clone(&self) -> Self {
                Intersection {
                    inner: match &self.inner {
                        IntersectionInner::Stitch { a, b } => {
                            IntersectionInner::Stitch { a: a.clone(), b: b.clone() }
                        }
                        IntersectionInner::Search { small_iter, large_set } => {
                            IntersectionInner::Search { small_iter: small_iter.clone(), large_set }
                        }
                        IntersectionInner::Answer(answer) => IntersectionInner::Answer(*answer),
                    },
                }
            }
        }
        impl<'a, T: Ord, A: AllocatorClone> Iterator for Intersection<'a, T, A> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                match &mut self.inner {
                    IntersectionInner::Stitch { a, b } => {
                        let mut a_next = a.next()?;
                        let mut b_next = b.next()?;
                        loop {
                            match a_next.cmp(b_next) {
                                Less => a_next = a.next()?,
                                Greater => b_next = b.next()?,
                                Equal => return Some(a_next),
                            }
                        }
                    }
                    IntersectionInner::Search { small_iter, large_set } => loop {
                        let small_next = small_iter.next()?;
                        if large_set.contains(small_next) {
                            return Some(small_next);
                        }
                    },
                    IntersectionInner::Answer(answer) => answer.take(),
                }
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                match &self.inner {
                    IntersectionInner::Stitch { a, b } => (0, Some(min(a.len(), b.len()))),
                    IntersectionInner::Search { small_iter, .. } => (0, Some(small_iter.len())),
                    IntersectionInner::Answer(None) => (0, Some(0)),
                    IntersectionInner::Answer(Some(_)) => (1, Some(1)),
                }
            }
            fn min(mut self) -> Option<&'a T> {
                self.next()
            }
        }
        impl<T: Ord, A: AllocatorClone> FusedIterator for Intersection<'_, T, A> {}
        impl<T> Clone for Union<'_, T> {
            fn clone(&self) -> Self {
                Union(self.0.clone())
            }
        }
        impl<'a, T: Ord> Iterator for Union<'a, T> {
            type Item = &'a T;
            fn next(&mut self) -> Option<&'a T> {
                let (a_next, b_next) = self.0.nexts(Self::Item::cmp);
                a_next.or(b_next)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let (a_len, b_len) = self.0.lens();
                (max(a_len, b_len), Some(a_len + b_len))
            }
            fn min(mut self) -> Option<&'a T> {
                self.next()
            }
        }
        impl<T: Ord> FusedIterator for Union<'_, T> {}
        #[derive(Clone)]
        pub struct Cursor<'a, K: 'a> {
            inner: super::map::Cursor<'a, K, SetValZST>,
        }
        impl<K: Debug> Debug for Cursor<'_, K> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("Cursor")
            }
        }
        pub struct CursorMut<
            'a,
            K: 'a,
        A = Global,
        > {
            inner: super::map::CursorMut<'a, K, SetValZST, A>,
        }
        impl<K: Debug, A> Debug for CursorMut<'_, K, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("CursorMut")
            }
        }
        pub struct CursorMutKey<
            'a,
            K: 'a,
        A = Global,
        > {
            inner: super::map::CursorMutKey<'a, K, SetValZST, A>,
        }
        impl<K: Debug, A> Debug for CursorMutKey<'_, K, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("CursorMutKey")
            }
        }
        impl<'a, K> Cursor<'a, K> {
            pub fn next(&mut self) -> Option<&'a K> {
                self.inner.next().map(|(k, _)| k)
            }
            pub fn prev(&mut self) -> Option<&'a K> {
                self.inner.prev().map(|(k, _)| k)
            }
            pub fn peek_next(&self) -> Option<&'a K> {
                self.inner.peek_next().map(|(k, _)| k)
            }
            pub fn peek_prev(&self) -> Option<&'a K> {
                self.inner.peek_prev().map(|(k, _)| k)
            }
        }
        impl<'a, T, A> CursorMut<'a, T, A> {
            pub fn next(&mut self) -> Option<&T> {
                self.inner.next().map(|(k, _)| k)
            }
            pub fn prev(&mut self) -> Option<&T> {
                self.inner.prev().map(|(k, _)| k)
            }
            pub fn peek_next(&mut self) -> Option<&T> {
                self.inner.peek_next().map(|(k, _)| k)
            }
            pub fn peek_prev(&mut self) -> Option<&T> {
                self.inner.peek_prev().map(|(k, _)| k)
            }
            pub fn as_cursor(&self) -> Cursor<'_, T> {
                Cursor { inner: self.inner.as_cursor() }
            }
            pub unsafe fn with_mutable_key(self) -> CursorMutKey<'a, T, A> {
                CursorMutKey { inner: unsafe { self.inner.with_mutable_key() } }
            }
        }
        impl<'a, T, A> CursorMutKey<'a, T, A> {
            pub fn next(&mut self) -> Option<&mut T> {
                self.inner.next().map(|(k, _)| k)
            }
            pub fn prev(&mut self) -> Option<&mut T> {
                self.inner.prev().map(|(k, _)| k)
            }
            pub fn peek_next(&mut self) -> Option<&mut T> {
                self.inner.peek_next().map(|(k, _)| k)
            }
            pub fn peek_prev(&mut self) -> Option<&mut T> {
                self.inner.peek_prev().map(|(k, _)| k)
            }
            pub fn as_cursor(&self) -> Cursor<'_, T> {
                Cursor { inner: self.inner.as_cursor() }
            }
        }
        impl<'a, T: Ord, A: AllocatorClone> CursorMut<'a, T, A> {
            pub unsafe fn insert_after_unchecked(&mut self, value: T) {
                unsafe { self.inner.insert_after_unchecked(value, SetValZST) }
            }
            pub unsafe fn insert_before_unchecked(&mut self, value: T) {
                unsafe { self.inner.insert_before_unchecked(value, SetValZST) }
            }
            pub fn insert_after(&mut self, value: T) -> Result<(), UnorderedKeyError> {
                self.inner.insert_after(value, SetValZST)
            }
            pub fn insert_before(&mut self, value: T) -> Result<(), UnorderedKeyError> {
                self.inner.insert_before(value, SetValZST)
            }
            pub fn remove_next(&mut self) -> Option<T> {
                self.inner.remove_next().map(|(k, _)| k)
            }
            pub fn remove_prev(&mut self) -> Option<T> {
                self.inner.remove_prev().map(|(k, _)| k)
            }
        }
        impl<'a, T: Ord, A: AllocatorClone> CursorMutKey<'a, T, A> {
            pub unsafe fn insert_after_unchecked(&mut self, value: T) {
                unsafe { self.inner.insert_after_unchecked(value, SetValZST) }
            }
            pub unsafe fn insert_before_unchecked(&mut self, value: T) {
                unsafe { self.inner.insert_before_unchecked(value, SetValZST) }
            }
            pub fn insert_after(&mut self, value: T) -> Result<(), UnorderedKeyError> {
                self.inner.insert_after(value, SetValZST)
            }
            pub fn insert_before(&mut self, value: T) -> Result<(), UnorderedKeyError> {
                self.inner.insert_before(value, SetValZST)
            }
            pub fn remove_next(&mut self) -> Option<T> {
                self.inner.remove_next().map(|(k, _)| k)
            }
            pub fn remove_prev(&mut self) -> Option<T> {
                self.inner.remove_prev().map(|(k, _)| k)
            }
        }
        pub use super::map::UnorderedKeyError;
    }
    mod set_val {
        #[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Default)]
        pub(super) struct SetValZST;
        pub(super) trait IsSetVal {
            fn is_set_val() -> bool;
        }
        impl<V> IsSetVal for V {
            default fn is_set_val() -> bool {
                false
            }
        }
        impl IsSetVal for SetValZST {
            fn is_set_val() -> bool {
                true
            }
        }
    }
    mod split {
        use crate::alloc::AllocatorClone;
        use crate::borrow::Borrow;
        use crate::{intrinsics, mem};
        use super::node::ForceResult::*;
        use super::node::Root;
        use super::search::SearchResult::*;
        impl<K, V> Root<K, V> {
            pub(super) fn calc_split_length(
                total_num: usize,
                root_a: &Root<K, V>,
                root_b: &Root<K, V>,
            ) -> (usize, usize) {
                let (length_a, length_b);
                if root_a.height() < root_b.height() {
                    length_a = root_a.reborrow().calc_length();
                    length_b = total_num - length_a;
                    debug_assert_eq!(length_b, root_b.reborrow().calc_length());
                } else {
                    length_b = root_b.reborrow().calc_length();
                    length_a = total_num - length_b;
                    debug_assert_eq!(length_a, root_a.reborrow().calc_length());
                }
                (length_a, length_b)
            }
            pub(super) fn split_off<Q: ?Sized + Ord, A: AllocatorClone>(
                &mut self,
                key: &Q,
                alloc: A,
            ) -> Self
            where
                K: Borrow<Q>,
            {
                let left_root = self;
                let mut right_root = Root::new_pillar(left_root.height(), alloc.clone());
                let mut left_node = left_root.borrow_mut();
                let mut right_node = right_root.borrow_mut();
                let mut split_edge = match left_node.search_node(key) {
                    Found(kv) => kv.left_edge(),
                    GoDown(edge) => edge,
                };
                let guard = mem::DropGuard::new((), |()| intrinsics::abort_immediate());
                loop {
                    split_edge.move_suffix(&mut right_node);
                    match (split_edge.force(), right_node.force()) {
                        (Internal(edge), Internal(node)) => {
                            left_node = edge.descend();
                            right_node = node.first_edge().descend();
                        }
                        (Leaf(_), Leaf(_)) => break,
                        _ => unreachable!(),
                    }
                    split_edge = match left_node.search_node(key) {
                        Found(kv) => kv.left_edge(),
                        GoDown(edge) => edge,
                    };
                }
                left_root.fix_right_border(alloc.clone());
                right_root.fix_left_border(alloc);
                mem::DropGuard::dismiss(guard);
                right_root
            }
            fn new_pillar<A: AllocatorClone>(height: usize, alloc: A) -> Self {
                let mut root = Root::new(alloc.clone());
                for _ in 0..height {
                    root.push_internal_level(alloc.clone());
                }
                root
            }
        }
    }
}
