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
pub mod vec_deque {

    use crate::clone::TrivialClone;
    use crate::cmp::{self, Ordering};
    use crate::hash::{Hash, Hasher};
    use crate::iter::{repeat_n, repeat_with};
    use crate::mem;
    use crate::mem::{ManuallyDrop, SizedTypeProperties};
    use crate::ops::{Index, IndexMut, Range, RangeBounds};
    use crate::{fmt, ptr, slice};
    use crate::alloc::{Allocator, AllocatorNightly, Global};
    use crate::collections::retain::retain_raw;
    use crate::collections::{TryReserveError, TryReserveErrorKind};
    use crate::raw_vec::RawVec;
    use crate::vec::Vec;
    #[macro_use]
    mod macros {
        macro_rules! __impl_slice_eq1 {
            ([$($vars:tt)*] $lhs:ty, $rhs:ty, $($constraints:tt)*) => {
                impl<T, U, A: Allocator, $($vars)*> PartialEq<$rhs> for $lhs
                where
                    T: PartialEq<U>,
                    $($constraints)*
                {
                    fn eq(&self, other: &$rhs) -> bool {
                        if self.len() != other.len() {
                            return false;
                        }
                        let (sa, sb) = self.as_slices();
                        let (oa, ob) = other[..].split_at(sa.len());
                        sa == oa && sb == ob
                    }
                }
            }
        }
    }
    pub use self::drain::Drain;
    mod drain {
        use crate::iter::FusedIterator;
        use crate::marker::PhantomData;
        use crate::mem::{self, SizedTypeProperties};
        use crate::ptr::NonNull;
        use crate::{fmt, ptr};
        use super::VecDeque;
        use super::index::WrappedIndex;
        use crate::alloc::{Allocator, Global};
        pub struct Drain<
            'a,
            T: 'a,
        A: Allocator = Global,
        > {
            pub(super) deque: NonNull<VecDeque<T, A>>,
            pub(super) drain_len: usize,
            pub(super) idx: usize,
            pub(super) tail_len: usize,
            pub(super) remaining: usize,
            _marker: PhantomData<&'a T>,
        }
        impl<'a, T, A: Allocator> Drain<'a, T, A> {
            pub(super) unsafe fn new(
                deque: &'a mut VecDeque<T, A>,
                drain_start: usize,
                drain_len: usize,
            ) -> Self {
                let orig_len = mem::replace(&mut deque.len, drain_start);
                let tail_len = orig_len - drain_start - drain_len;
                Drain {
                    deque: NonNull::from(deque),
                    drain_len,
                    idx: drain_start,
                    tail_len,
                    remaining: drain_len,
                    _marker: PhantomData,
                }
            }
            pub(super) unsafe fn as_slices(&self) -> (*mut [T], *mut [T]) {
                unsafe {
                    let deque = self.deque.as_ref();
                    let logical_remaining_range = self.idx..self.idx + self.remaining;
                    let (a_range, b_range) =
                        deque.slice_ranges(logical_remaining_range.clone(), logical_remaining_range.end);
                    (deque.buffer_range(a_range), deque.buffer_range(b_range))
                }
            }
            #[inline]
            pub fn allocator(&self) -> &A {
                unsafe { self.deque.as_ref().allocator() }
            }
        }
        impl<T: fmt::Debug, A: Allocator> fmt::Debug for Drain<'_, T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Drain")
                    .field(&self.drain_len)
                    .field(&self.idx)
                    .field(&self.tail_len)
                    .field(&self.remaining)
                    .finish()
            }
        }
        unsafe impl<T: Sync, A: Allocator + Sync> Sync for Drain<'_, T, A> {}
        unsafe impl<T: Send, A: Allocator + Send> Send for Drain<'_, T, A> {}
        impl<T, A: Allocator> Drop for Drain<'_, T, A> {
            fn drop(&mut self) {
                struct DropGuard<'r, 'a, T, A: Allocator>(&'r mut Drain<'a, T, A>);
                let guard = DropGuard(self);
                if mem::needs_drop::<T>() && guard.0.remaining != 0 {
                    let (front, back) = unsafe { guard.0.as_slices() };
                    guard.0.idx += front.len();
                    guard.0.remaining -= front.len();
                    unsafe { ptr::drop_in_place(front) };
                    guard.0.remaining = 0;
                    unsafe { ptr::drop_in_place(back) };
                }
                impl<'r, 'a, T, A: Allocator> Drop for DropGuard<'r, 'a, T, A> {
                    #[inline]
                    fn drop(&mut self) {
                        if mem::needs_drop::<T>() && self.0.remaining != 0 {
                            unsafe {
                                let (front, back) = self.0.as_slices();
                                ptr::drop_in_place(front);
                                ptr::drop_in_place(back);
                            }
                        }
                        let source_deque = unsafe { self.0.deque.as_mut() };
                        let drain_len = self.0.drain_len;
                        let head_len = source_deque.len;
                        let tail_len = self.0.tail_len;
                        let new_len = head_len + tail_len;
                        if T::IS_ZST {
                            source_deque.len = new_len;
                            return;
                        }
                        if head_len != 0 && tail_len != 0 {
                            join_head_and_tail_wrapping(source_deque, drain_len, head_len, tail_len);
                            #[cold]
                            fn join_head_and_tail_wrapping<T, A: Allocator>(
                                source_deque: &mut VecDeque<T, A>,
                                drain_len: usize,
                                head_len: usize,
                                tail_len: usize,
                            ) {
                                let (src, dst, len);
                                if head_len < tail_len {
                                    src = source_deque.head;
                                    dst = source_deque.to_wrapped_index(drain_len);
                                    len = head_len;
                                } else {
                                    src = source_deque.to_wrapped_index(head_len + drain_len);
                                    dst = source_deque.to_wrapped_index(head_len);
                                    len = tail_len;
                                };
                                unsafe {
                                    source_deque.wrap_copy(src, dst, len);
                                }
                            }
                        }
                        if new_len == 0 {
                            source_deque.head = WrappedIndex::zero();
                        } else if head_len < tail_len {
                            source_deque.head = source_deque.to_wrapped_index(drain_len);
                        }
                        source_deque.len = new_len;
                    }
                }
            }
        }
        impl<T, A: Allocator> Iterator for Drain<'_, T, A> {
            type Item = T;
            #[inline]
            fn next(&mut self) -> Option<T> {
                if self.remaining == 0 {
                    return None;
                }
                let wrapped_idx = unsafe { self.deque.as_ref().to_wrapped_index(self.idx) };
                self.idx += 1;
                self.remaining -= 1;
                Some(unsafe { self.deque.as_mut().buffer_read(wrapped_idx) })
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                let len = self.remaining;
                (len, Some(len))
            }
        }
        impl<T, A: Allocator> DoubleEndedIterator for Drain<'_, T, A> {
            #[inline]
            fn next_back(&mut self) -> Option<T> {
                if self.remaining == 0 {
                    return None;
                }
                self.remaining -= 1;
                let wrapped_idx =
                    unsafe { self.deque.as_ref().to_wrapped_index(self.idx + self.remaining) };
                Some(unsafe { self.deque.as_mut().buffer_read(wrapped_idx) })
            }
        }
        impl<T, A: Allocator> ExactSizeIterator for Drain<'_, T, A> {}
        impl<T, A: Allocator> FusedIterator for Drain<'_, T, A> {}
    }
    pub use self::extract_if::ExtractIf;
    mod extract_if {
        use crate::ops::{Range, RangeBounds};
        use crate::{fmt, ptr, slice};
        use super::VecDeque;
        use crate::alloc::{Allocator, Global};
        pub struct ExtractIf<
            'a,
            T,
            F,
        A: Allocator = Global,
        > {
            vec: &'a mut VecDeque<T, A>,
            idx: usize,
            end: usize,
            del: usize,
            old_len: usize,
            pred: F,
        }
        impl<'a, T, F, A: Allocator> ExtractIf<'a, T, F, A> {
            pub(super) fn new<R: RangeBounds<usize>>(
                vec: &'a mut VecDeque<T, A>,
                pred: F,
                range: R,
            ) -> Self {
                let old_len = vec.len();
                let Range { start, end } = slice::range(range, ..old_len);
                vec.len = 0;
                ExtractIf { vec, idx: start, del: 0, end, old_len, pred }
            }
            #[inline]
            pub fn allocator(&self) -> &A {
                self.vec.allocator()
            }
        }
        impl<T, F, A: Allocator> Iterator for ExtractIf<'_, T, F, A>
        where
            F: FnMut(&mut T) -> bool,
        {
            type Item = T;
            fn next(&mut self) -> Option<T> {
                while self.idx < self.end {
                    let i = self.idx;
                    let idx = self.vec.to_wrapped_index(i);
                    let cur = unsafe { &mut *self.vec.ptr().add(idx.as_index()) };
                    let drained = (self.pred)(cur);
                    self.idx += 1;
                    if drained {
                        self.del += 1;
                        return Some(unsafe { ptr::read(cur) });
                    } else if self.del > 0 {
                        let hole_slot = self.vec.to_wrapped_index(i - self.del);
                        unsafe { self.vec.wrap_copy(idx, hole_slot, 1) };
                    }
                }
                None
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (0, Some(self.end - self.idx))
            }
        }
        impl<T, F, A: Allocator> Drop for ExtractIf<'_, T, F, A> {
            fn drop(&mut self) {
                if self.del > 0 {
                    let src = self.vec.to_wrapped_index(self.idx);
                    let dst = self.vec.to_wrapped_index(self.idx - self.del);
                    let len = self.old_len - self.idx;
                    unsafe { self.vec.wrap_copy(src, dst, len) };
                }
                self.vec.len = self.old_len - self.del;
            }
        }
        impl<T, F, A> fmt::Debug for ExtractIf<'_, T, F, A>
        where
            T: fmt::Debug,
            A: Allocator,
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let peek = if self.idx < self.end {
                    let idx = self.vec.to_wrapped_index(self.idx);
                    Some(unsafe { &*self.vec.ptr().add(idx.as_index()) })
                } else {
                    None
                };
                f.debug_struct("ExtractIf").field("peek", &peek).finish_non_exhaustive()
            }
        }
    }
    pub use self::iter_mut::IterMut;
    mod iter_mut {
        use crate::iter::{FusedIterator, TrustedLen};
        use crate::num::NonZero;
        use crate::ops::Try;
        use crate::{fmt, mem, slice};
        pub struct IterMut<'a, T: 'a> {
            i1: slice::IterMut<'a, T>,
            i2: slice::IterMut<'a, T>,
        }
        impl<'a, T> IterMut<'a, T> {
            pub(super) fn new(i1: slice::IterMut<'a, T>, i2: slice::IterMut<'a, T>) -> Self {
                Self { i1, i2 }
            }
            pub fn into_slices(self) -> (&'a mut [T], &'a mut [T]) {
                (self.i1.into_slice(), self.i2.into_slice())
            }
            pub fn as_slices(&self) -> (&[T], &[T]) {
                (self.i1.as_slice(), self.i2.as_slice())
            }
            pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
                (self.i1.as_mut_slice(), self.i2.as_mut_slice())
            }
        }
        impl<T: fmt::Debug> fmt::Debug for IterMut<'_, T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("IterMut").field(&self.i1.as_slice()).field(&self.i2.as_slice()).finish()
            }
        }
        impl<T> Default for IterMut<'_, T> {
            fn default() -> Self {
                IterMut { i1: Default::default(), i2: Default::default() }
            }
        }
        impl<'a, T> Iterator for IterMut<'a, T> {
            type Item = &'a mut T;
            #[inline]
            fn next(&mut self) -> Option<&'a mut T> {
                match self.i1.next() {
                    Some(val) => Some(val),
                    None => {
                        mem::swap(&mut self.i1, &mut self.i2);
                        self.i1.next()
                    }
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                let len = self.len();
                (len, Some(len))
            }
            fn fold<Acc, F>(self, accum: Acc, mut f: F) -> Acc
            where
                F: FnMut(Acc, Self::Item) -> Acc,
            {
                let accum = self.i1.fold(accum, &mut f);
                self.i2.fold(accum, &mut f)
            }
            fn try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
            where
                F: FnMut(B, Self::Item) -> R,
                R: Try<Output = B>,
            {
                let acc = self.i1.try_fold(init, &mut f)?;
                self.i2.try_fold(acc, &mut f)
            }
            #[inline]
            fn last(mut self) -> Option<&'a mut T> {
                self.next_back()
            }
        }
        impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
            #[inline]
            fn next_back(&mut self) -> Option<&'a mut T> {
                match self.i2.next_back() {
                    Some(val) => Some(val),
                    None => {
                        mem::swap(&mut self.i1, &mut self.i2);
                        self.i2.next_back()
                    }
                }
            }
        }
        impl<T> ExactSizeIterator for IterMut<'_, T> {
            fn len(&self) -> usize {
                self.i1.len() + self.i2.len()
            }
        }
        impl<T> FusedIterator for IterMut<'_, T> {}
        unsafe impl<T> TrustedLen for IterMut<'_, T> {}
    }
    pub use self::into_iter::IntoIter;
    mod into_iter {
        use crate::iter::{FusedIterator, TrustedLen};
        use crate::mem::MaybeUninit;
        use crate::num::NonZero;
        use crate::ops::Try;
        use crate::{array, fmt, ptr};
        use super::VecDeque;
        use super::index::WrappedIndex;
        use crate::alloc::{Allocator, Global};
        #[derive(Clone)]
        pub struct IntoIter<
            T,
        A: Allocator = Global,
        > {
            inner: VecDeque<T, A>,
        }
        impl<T, A: Allocator> IntoIter<T, A> {
            pub(super) fn new(inner: VecDeque<T, A>) -> Self {
                IntoIter { inner }
            }
            pub(super) fn into_vecdeque(self) -> VecDeque<T, A> {
                self.inner
            }
            #[inline]
            pub fn allocator(&self) -> &A {
                self.inner.allocator()
            }
        }
        impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("IntoIter").field(&self.inner).finish()
            }
        }
        impl<T, A: Allocator> Iterator for IntoIter<T, A> {
            type Item = T;
            #[inline]
            fn next(&mut self) -> Option<T> {
                self.inner.pop_front()
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                let len = self.inner.len();
                (len, Some(len))
            }
            #[inline]
            fn count(self) -> usize {
                self.inner.len
            }
            fn try_fold<B, F, R>(&mut self, mut init: B, mut f: F) -> R
            where
                F: FnMut(B, Self::Item) -> R,
                R: Try<Output = B>,
            {
                struct Guard<'a, T, A: Allocator> {
                    deque: &'a mut VecDeque<T, A>,
                    consumed: usize,
                }
                impl<'a, T, A: Allocator> Drop for Guard<'a, T, A> {
                    fn drop(&mut self) {
                        self.deque.len -= self.consumed;
                        self.deque.head = self.deque.to_wrapped_index(self.consumed);
                    }
                }
                let mut guard = Guard { deque: &mut self.inner, consumed: 0 };
                let (head, tail) = guard.deque.as_slices();
                init = head
                    .iter()
                    .map(|elem| {
                        guard.consumed += 1;
                        unsafe { ptr::read(elem) }
                    })
                    .try_fold(init, &mut f)?;
                tail.iter()
                    .map(|elem| {
                        guard.consumed += 1;
                        unsafe { ptr::read(elem) }
                    })
                    .try_fold(init, &mut f)
            }
            #[inline]
            fn fold<B, F>(mut self, init: B, mut f: F) -> B
            where
                F: FnMut(B, Self::Item) -> B,
            {
                match self.try_fold(init, |b, item| Ok::<B, !>(f(b, item))) {
                    Ok(b) => b,
                }
            }
            #[inline]
            fn last(mut self) -> Option<Self::Item> {
                self.inner.pop_back()
            }
        }
        impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
            #[inline]
            fn next_back(&mut self) -> Option<T> {
                self.inner.pop_back()
            }
        }
        impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {
        }
        impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}
        unsafe impl<T, A: Allocator> TrustedLen for IntoIter<T, A> {}
    }
    pub use self::iter::Iter;
    mod iter {
        use crate::iter::{FusedIterator, TrustedLen};
        use crate::num::NonZero;
        use crate::ops::Try;
        use crate::{fmt, mem, slice};
        pub struct Iter<'a, T: 'a> {
            i1: slice::Iter<'a, T>,
            i2: slice::Iter<'a, T>,
        }
        impl<'a, T> Iter<'a, T> {
            pub(super) fn new(i1: slice::Iter<'a, T>, i2: slice::Iter<'a, T>) -> Self {
                Self { i1, i2 }
            }
            pub fn as_slices(&self) -> (&'a [T], &'a [T]) {
                (self.i1.as_slice(), self.i2.as_slice())
            }
        }
        impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("Iter").field(&self.i1.as_slice()).field(&self.i2.as_slice()).finish()
            }
        }
        impl<T> Default for Iter<'_, T> {
            fn default() -> Self {
                Iter { i1: Default::default(), i2: Default::default() }
            }
        }
        impl<T> Clone for Iter<'_, T> {
            fn clone(&self) -> Self {
                Iter { i1: self.i1.clone(), i2: self.i2.clone() }
            }
        }
        impl<'a, T> Iterator for Iter<'a, T> {
            type Item = &'a T;
            #[inline]
            fn next(&mut self) -> Option<&'a T> {
                match self.i1.next() {
                    Some(val) => Some(val),
                    None => {
                        mem::swap(&mut self.i1, &mut self.i2);
                        self.i1.next()
                    }
                }
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                let len = self.len();
                (len, Some(len))
            }
            fn fold<Acc, F>(self, accum: Acc, mut f: F) -> Acc
            where
                F: FnMut(Acc, Self::Item) -> Acc,
            {
                let accum = self.i1.fold(accum, &mut f);
                self.i2.fold(accum, &mut f)
            }
            fn try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
            where
                F: FnMut(B, Self::Item) -> R,
                R: Try<Output = B>,
            {
                let acc = self.i1.try_fold(init, &mut f)?;
                self.i2.try_fold(acc, &mut f)
            }
            #[inline]
            fn last(mut self) -> Option<&'a T> {
                self.next_back()
            }
        }
        impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
            #[inline]
            fn next_back(&mut self) -> Option<&'a T> {
                match self.i2.next_back() {
                    Some(val) => Some(val),
                    None => {
                        mem::swap(&mut self.i1, &mut self.i2);
                        self.i2.next_back()
                    }
                }
            }
        }
        impl<T> ExactSizeIterator for Iter<'_, T> {
            fn len(&self) -> usize {
                self.i1.len() + self.i2.len()
            }
        }
        impl<T> FusedIterator for Iter<'_, T> {}
        unsafe impl<T> TrustedLen for Iter<'_, T> {}
    }
    use self::spec_extend::{SpecExtend, SpecExtendFront};
    mod spec_extend {
        use crate::iter::{Copied, Rev, TrustedLen};
        use crate::slice;
        use super::{Drain, VecDeque};
        use crate::alloc::Allocator;
        #[cfg(not(test))]
        use crate::vec;
        pub(super) trait SpecExtend<T, I> {
            fn spec_extend(&mut self, iter: I);
        }
        impl<T, I, A: Allocator> SpecExtend<T, I> for VecDeque<T, A>
        where
            I: Iterator<Item = T>,
        {
            default fn spec_extend(&mut self, mut iter: I) {
                while let Some(element) = iter.next() {
                    let (lower, _) = iter.size_hint();
                    self.reserve(lower.saturating_add(1));
                    unsafe { self.push_unchecked(element) };
                    while self.len < self.capacity() {
                        let Some(element) = iter.next() else {
                            return;
                        };
                        unsafe { self.push_unchecked(element) };
                    }
                }
            }
        }
        impl<T, I, A: Allocator> SpecExtend<T, I> for VecDeque<T, A>
        where
            I: TrustedLen<Item = T>,
        {
            default fn spec_extend(&mut self, iter: I) {
                let (low, high) = iter.size_hint();
                if let Some(additional) = high {
                    debug_assert_eq!(
                        low,
                        additional,
                        "TrustedLen iterator's size hint is not exact: {:?}",
                        (low, high)
                    );
                    self.reserve(additional);
                    let written = unsafe {
                        self.write_iter_wrapping(self.to_wrapped_index(self.len), iter, additional)
                    };
                    debug_assert_eq!(
                        additional, written,
                        "The number of items written to VecDeque doesn't match the TrustedLen size hint"
                    );
                } else {
                    panic!("capacity overflow");
                }
            }
        }
        #[cfg(not(test))]
        impl<T, A1: Allocator, A2: Allocator> SpecExtend<T, vec::IntoIter<T, A2>> for VecDeque<T, A1> {
            fn spec_extend(&mut self, iterator: vec::IntoIter<T, A2>) {
                let slice = iterator.as_slice();
                self.reserve(slice.len());
                unsafe {
                    self.copy_slice(self.to_wrapped_index(self.len), slice);
                }
                self.len += slice.len();
                iterator.forget_remaining_elements_and_dealloc();
            }
        }
        impl<'a, T: 'a, I, A: Allocator> SpecExtend<&'a T, I> for VecDeque<T, A>
        where
            I: Iterator<Item = &'a T>,
            T: Copy,
        {
            default fn spec_extend(&mut self, iterator: I) {
                <Self as SpecExtend<T, Copied<I>>>::spec_extend(self, iterator.copied())
            }
        }
        impl<'a, T: 'a, A: Allocator> SpecExtend<&'a T, slice::Iter<'a, T>> for VecDeque<T, A>
        where
            T: Copy,
        {
            fn spec_extend(&mut self, iterator: slice::Iter<'a, T>) {
                let slice = iterator.as_slice();
                self.reserve(slice.len());
                unsafe {
                    self.copy_slice(self.to_wrapped_index(self.len), slice);
                }
                self.len += slice.len();
            }
        }
        pub(super) trait SpecExtendFront<T, I> {
            fn spec_extend_front(&mut self, iter: I);
        }
        impl<T, I, A: Allocator> SpecExtendFront<T, I> for VecDeque<T, A>
        where
            I: Iterator<Item = T>,
        {
            default fn spec_extend_front(&mut self, mut iter: I) {
                while let Some(element) = iter.next() {
                    let (lower, _) = iter.size_hint();
                    self.reserve(lower.saturating_add(1));
                    unsafe { self.push_front_unchecked(element) };
                    while self.len < self.capacity() {
                        let Some(element) = iter.next() else {
                            return;
                        };
                        unsafe { self.push_front_unchecked(element) };
                    }
                }
            }
        }
        #[cfg(not(test))]
        impl<T, A1: Allocator, A2: Allocator> SpecExtendFront<T, vec::IntoIter<T, A2>> for VecDeque<T, A1> {
            fn spec_extend_front(&mut self, iterator: vec::IntoIter<T, A2>) {
                let slice = iterator.as_slice();
                self.reserve(slice.len());
                unsafe { prepend_reversed(self, slice) };
                iterator.forget_remaining_elements_and_dealloc();
            }
        }
        #[cfg(not(test))]
        impl<T, A1: Allocator, A2: Allocator> SpecExtendFront<T, Rev<vec::IntoIter<T, A2>>>
            for VecDeque<T, A1>
        {
            fn spec_extend_front(&mut self, iterator: Rev<vec::IntoIter<T, A2>>) {
                let iterator = iterator.into_inner();
                let slice = iterator.as_slice();
                self.reserve(slice.len());
                unsafe { prepend(self, slice) };
                iterator.forget_remaining_elements_and_dealloc();
            }
        }
        impl<'a, T, A: Allocator> SpecExtendFront<T, Copied<slice::Iter<'a, T>>> for VecDeque<T, A>
        where
            Copied<slice::Iter<'a, T>>: Iterator<Item = T>,
        {
            fn spec_extend_front(&mut self, iter: Copied<slice::Iter<'a, T>>) {
                let slice = iter.into_inner().as_slice();
                self.reserve(slice.len());
                unsafe { prepend_reversed(self, slice) };
            }
        }
        impl<'a, T, A: Allocator> SpecExtendFront<T, Rev<Copied<slice::Iter<'a, T>>>> for VecDeque<T, A>
        where
            Rev<Copied<slice::Iter<'a, T>>>: Iterator<Item = T>,
        {
            fn spec_extend_front(&mut self, iter: Rev<Copied<slice::Iter<'a, T>>>) {
                let slice = iter.into_inner().into_inner().as_slice();
                self.reserve(slice.len());
                unsafe { prepend(self, slice) };
            }
        }
        impl<'a, T, A1: Allocator, A2: Allocator> SpecExtendFront<T, Drain<'a, T, A2>> for VecDeque<T, A1> {
            fn spec_extend_front(&mut self, mut iter: Drain<'a, T, A2>) {
                if iter.remaining == 0 {
                    return;
                }
                self.reserve(iter.remaining);
                let (left, right) = unsafe { iter.as_slices() };
                unsafe {
                    prepend_reversed(self, &*left);
                    prepend_reversed(self, &*right)
                };
                iter.idx += iter.remaining;
                iter.remaining = 0;
            }
        }
        impl<'a, T, A1: Allocator, A2: Allocator> SpecExtendFront<T, Rev<Drain<'a, T, A2>>>
            for VecDeque<T, A1>
        {
            fn spec_extend_front(&mut self, iter: Rev<Drain<'a, T, A2>>) {
                let mut iter = iter.into_inner();
                if iter.remaining == 0 {
                    return;
                }
                self.reserve(iter.remaining);
                let (left, right) = unsafe { iter.as_slices() };
                unsafe {
                    prepend(self, &*right);
                    prepend(self, &*left);
                }
                iter.idx += iter.remaining;
                iter.remaining = 0;
            }
        }
        unsafe fn prepend<T, A: Allocator>(deque: &mut VecDeque<T, A>, slice: &[T]) {
            unsafe {
                deque.head = deque.wrap_sub(deque.head, slice.len());
                deque.copy_slice(deque.head, slice);
                deque.len += slice.len();
            }
        }
        unsafe fn prepend_reversed<T, A: Allocator>(deque: &mut VecDeque<T, A>, slice: &[T]) {
            unsafe {
                deque.head = deque.wrap_sub(deque.head, slice.len());
                deque.copy_slice_reversed(deque.head, slice);
                deque.len += slice.len();
            }
        }
    }
    use self::spec_from_iter::SpecFromIter;
    mod spec_from_iter {
        use super::{IntoIter, VecDeque};
        pub(super) trait SpecFromIter<T, I> {
            fn spec_from_iter(iter: I) -> Self;
        }
        impl<T, I> SpecFromIter<T, I> for VecDeque<T>
        where
            I: Iterator<Item = T>,
        {
            default fn spec_from_iter(iterator: I) -> Self {
                crate::vec::Vec::from_iter(iterator).into()
            }
        }
        #[cfg(not(test))]
        impl<T> SpecFromIter<T, crate::vec::IntoIter<T>> for VecDeque<T> {
            #[inline]
            fn spec_from_iter(iterator: crate::vec::IntoIter<T>) -> Self {
                iterator.into_vecdeque()
            }
        }
        impl<T> SpecFromIter<T, IntoIter<T>> for VecDeque<T> {
            #[inline]
            fn spec_from_iter(iterator: IntoIter<T>) -> Self {
                iterator.into_vecdeque()
            }
        }
    }
    pub use self::splice::Splice;
    mod splice {
        use crate::alloc::Allocator;
        use crate::alloc::Global;
        use crate::collections::vec_deque::Drain;
        use crate::vec::Vec;
        #[derive(Debug)]
        pub struct Splice<
            'a,
            I: Iterator + 'a,
        A: Allocator + 'a = Global,
        > {
            pub(super) drain: Drain<'a, I::Item, A>,
            pub(super) replace_with: I,
        }
        impl<I: Iterator, A: Allocator> Iterator for Splice<'_, I, A> {
            type Item = I::Item;
            fn next(&mut self) -> Option<Self::Item> {
                self.drain.next()
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                self.drain.size_hint()
            }
        }
        impl<I: Iterator, A: Allocator> DoubleEndedIterator for Splice<'_, I, A> {
            fn next_back(&mut self) -> Option<Self::Item> {
                self.drain.next_back()
            }
        }
        impl<I: Iterator, A: Allocator> ExactSizeIterator for Splice<'_, I, A> {}
        impl<I: Iterator, A: Allocator> Drop for Splice<'_, I, A> {
            fn drop(&mut self) {
                self.drain.by_ref().for_each(drop);
                let tail_len = self.drain.tail_len;
                unsafe {
                    if tail_len == 0 {
                        self.drain.deque.as_mut().extend(self.replace_with.by_ref());
                        return;
                    }
                    if !self.drain.fill(&mut self.replace_with) {
                        return;
                    }
                    let (lower_bound, _upper_bound) = self.replace_with.size_hint();
                    if lower_bound > 0 {
                        self.drain.move_tail(lower_bound);
                        if !self.drain.fill(&mut self.replace_with) {
                            return;
                        }
                    }
                    let mut collected = self.replace_with.by_ref().collect::<Vec<I::Item>>().into_iter();
                    if collected.len() > 0 {
                        self.drain.move_tail(collected.len());
                        let filled = self.drain.fill(&mut collected);
                        debug_assert!(filled);
                        debug_assert_eq!(collected.len(), 0);
                    }
                }
            }
        }
        impl<T, A: Allocator> Drain<'_, T, A> {
            unsafe fn fill<I: Iterator<Item = T>>(&mut self, replace_with: &mut I) -> bool {
                let deque = unsafe { self.deque.as_mut() };
                let range_start = deque.len;
                let range_end = range_start + self.drain_len;
                for idx in range_start..range_end {
                    if let Some(new_item) = replace_with.next() {
                        let index = deque.to_wrapped_index(idx);
                        unsafe { deque.buffer_write(index, new_item) };
                        deque.len += 1;
                        self.drain_len -= 1;
                    } else {
                        return false;
                    }
                }
                true
            }
            unsafe fn move_tail(&mut self, additional: usize) {
                let deque = unsafe { self.deque.as_mut() };
                let drain_start = deque.len;
                let tail_start = drain_start + self.drain_len;
                let actual_len = drain_start + self.tail_len + self.drain_len;
                let new_cap = actual_len.checked_add(additional).expect("capacity overflow");
                let old_cap = deque.capacity();
                if new_cap > old_cap {
                    deque.buf.reserve(actual_len, additional);
                    deque.len = actual_len;
                    unsafe {
                        deque.handle_capacity_increase(old_cap);
                    }
                }
                let new_tail_start = tail_start + additional;
                unsafe {
                    deque.wrap_copy(
                        deque.to_wrapped_index(tail_start),
                        deque.to_wrapped_index(new_tail_start),
                        self.tail_len,
                    );
                }
                deque.len = drain_start;
                self.drain_len += additional;
            }
        }
    }
    pub struct VecDeque<
        T,
    A: Allocator = Global,
    > {
        head: WrappedIndex,
        len: usize,
        buf: RawVec<T, A>,
    }
    impl<T: Clone, A: Allocator + Clone> Clone for VecDeque<T, A> {
        fn clone(&self) -> Self {
            let mut deq = Self::with_capacity_in(self.len(), self.allocator().clone());
            deq.extend(self.iter().cloned());
            deq
        }
        fn clone_from(&mut self, source: &Self) {
            self.clear();
            self.extend(source.iter().cloned());
        }
    }
    struct Dropper<'a, T>(&'a mut [T]);
    impl<T> Drop for Dropper<'_, T> {
        fn drop(&mut self) {
            unsafe {
                ptr::drop_in_place(self.0);
            }
        }
    }
    impl<T, A: Allocator> Drop for VecDeque<T, A> {
        fn drop(&mut self) {
            let (front, back) = self.as_mut_slices();
            unsafe {
                let _back_dropper = Dropper(back);
                ptr::drop_in_place(front);
            }
        }
    }
    impl<T> Default for VecDeque<T> {
        #[inline]
        fn default() -> VecDeque<T> {
            VecDeque::new()
        }
    }
    impl<T, A: Allocator> VecDeque<T, A> {
        #[inline]
        fn ptr(&self) -> *mut T {
            self.buf.ptr()
        }
        #[inline]
        unsafe fn push_unchecked(&mut self, element: T) {
            unsafe { self.buffer_write(self.to_wrapped_index(self.len), element) };
            self.len += 1;
        }
        #[inline]
        unsafe fn push_front_unchecked(&mut self, element: T) {
            self.head = self.wrap_sub(self.head, 1);
            unsafe { self.buffer_write(self.head, element) };
            self.len += 1;
        }
        #[inline]
        unsafe fn buffer_read(&mut self, off: WrappedIndex) -> T {
            unsafe { ptr::read(self.ptr().add(off.as_index())) }
        }
        #[inline]
        unsafe fn buffer_write(&mut self, off: WrappedIndex, value: T) -> &mut T {
            unsafe {
                let ptr = self.ptr().add(off.as_index());
                ptr::write(ptr, value);
                &mut *ptr
            }
        }
        #[inline]
        unsafe fn buffer_range(&self, range: Range<usize>) -> *mut [T] {
            unsafe { self.ptr().add(range.start).cast_slice(range.end - range.start) }
        }
        #[inline]
        fn is_full(&self) -> bool {
            self.len == self.capacity()
        }
        #[inline]
        fn wrap_add(&self, idx: WrappedIndex, addend: usize) -> WrappedIndex {
            wrap_index(idx.as_index().wrapping_add(addend), self.capacity())
        }
        #[inline]
        fn to_wrapped_index(&self, idx: usize) -> WrappedIndex {
            self.wrap_add(self.head, idx)
        }
        #[inline]
        fn wrap_sub(&self, idx: WrappedIndex, subtrahend: usize) -> WrappedIndex {
            wrap_index(
                idx.as_index().wrapping_sub(subtrahend).wrapping_add(self.capacity()),
                self.capacity(),
            )
        }
        unsafe fn nonoverlapping_ranges(
            &mut self,
            src: usize,
            dst: usize,
            count: usize,
            head: WrappedIndex,
        ) -> [(*const T, *mut T, usize); 2] {
            debug_assert!(
                src.abs_diff(dst) >= count,
                "`src` and `dst` must not overlap. src={src} dst={dst} count={count}",
            );
            debug_assert!(
                src.max(dst) + count <= self.capacity(),
                "ranges must be in bounds. src={src} dst={dst} count={count} cap={}",
                self.capacity(),
            );
            let wrapped_src = self.wrap_add(head, src);
            let wrapped_dst = self.wrap_add(head, dst);
            let room_after_src = self.capacity() - wrapped_src.as_index();
            let room_after_dst = self.capacity() - wrapped_dst.as_index();
            let src_wraps = room_after_src < count;
            let dst_wraps = room_after_dst < count;
            debug_assert!(
                !(src_wraps && dst_wraps),
                "BUG: at most one of src and dst can wrap. src={src} dst={dst} count={count} cap={}",
                self.capacity(),
            );
            unsafe {
                let ptr = self.ptr();
                let src_ptr = ptr.add(wrapped_src.as_index());
                let dst_ptr = ptr.add(wrapped_dst.as_index());
                if src_wraps {
                    [
                        (src_ptr, dst_ptr, room_after_src),
                        (ptr, dst_ptr.add(room_after_src), count - room_after_src),
                    ]
                } else if dst_wraps {
                    [
                        (src_ptr, dst_ptr, room_after_dst),
                        (src_ptr.add(room_after_dst), ptr, count - room_after_dst),
                    ]
                } else {
                    [
                        (src_ptr, dst_ptr, count),
                        (ptr::null(), ptr::null_mut(), 0),
                    ]
                }
            }
        }
        #[inline]
        unsafe fn copy(&mut self, src: WrappedIndex, dst: WrappedIndex, len: usize) {
            debug_assert!(
                dst + len <= self.capacity(),
                "cpy dst={} src={} len={} cap={}",
                dst,
                src,
                len,
                self.capacity()
            );
            debug_assert!(
                src + len <= self.capacity(),
                "cpy dst={} src={} len={} cap={}",
                dst,
                src,
                len,
                self.capacity()
            );
            unsafe {
                ptr::copy(self.ptr().add(src.as_index()), self.ptr().add(dst.as_index()), len);
            }
        }
        #[inline]
        unsafe fn copy_nonoverlapping(&mut self, src: WrappedIndex, dst: WrappedIndex, len: usize) {
            debug_assert!(
                dst + len <= self.capacity(),
                "cno dst={} src={} len={} cap={}",
                dst,
                src,
                len,
                self.capacity()
            );
            debug_assert!(
                src + len <= self.capacity(),
                "cno dst={} src={} len={} cap={}",
                dst,
                src,
                len,
                self.capacity()
            );
            unsafe {
                ptr::copy_nonoverlapping(
                    self.ptr().add(src.as_index()),
                    self.ptr().add(dst.as_index()),
                    len,
                );
            }
        }
        unsafe fn wrap_copy(&mut self, src: WrappedIndex, dst: WrappedIndex, len: usize) {
            debug_assert!(
                cmp::min(src.abs_diff(dst), self.capacity() - src.abs_diff(dst)) + len
                    <= self.capacity(),
                "wrc dst={} src={} len={} cap={}",
                dst,
                src,
                len,
                self.capacity()
            );
            if T::IS_ZST || src == dst || len == 0 {
                return;
            }
            let dst_after_src = self.wrap_sub(dst, src.as_index()) < len;
            let src_pre_wrap_len = self.capacity() - src.as_index();
            let dst_pre_wrap_len = self.capacity() - dst.as_index();
            let src_wraps = src_pre_wrap_len < len;
            let dst_wraps = dst_pre_wrap_len < len;
            match (dst_after_src, src_wraps, dst_wraps) {
                (_, false, false) => {
                    unsafe {
                        self.copy(src, dst, len);
                    }
                }
                (false, false, true) => {
                    unsafe {
                        self.copy(src, dst, dst_pre_wrap_len);
                        self.copy(
                            src.add(dst_pre_wrap_len),
                            WrappedIndex::zero(),
                            len - dst_pre_wrap_len,
                        );
                    }
                }
                (true, false, true) => {
                    unsafe {
                        self.copy(
                            src.add(dst_pre_wrap_len),
                            WrappedIndex::zero(),
                            len - dst_pre_wrap_len,
                        );
                        self.copy(src, dst, dst_pre_wrap_len);
                    }
                }
                (false, true, false) => {
                    unsafe {
                        self.copy(src, dst, src_pre_wrap_len);
                        self.copy(
                            WrappedIndex::zero(),
                            dst.add(src_pre_wrap_len),
                            len - src_pre_wrap_len,
                        );
                    }
                }
                (true, true, false) => {
                    unsafe {
                        self.copy(
                            WrappedIndex::zero(),
                            dst.add(src_pre_wrap_len),
                            len - src_pre_wrap_len,
                        );
                        self.copy(src, dst, src_pre_wrap_len);
                    }
                }
                (false, true, true) => {
                    debug_assert!(dst_pre_wrap_len > src_pre_wrap_len);
                    let delta = dst_pre_wrap_len - src_pre_wrap_len;
                    unsafe {
                        self.copy(src, dst, src_pre_wrap_len);
                        self.copy(WrappedIndex::zero(), dst.add(src_pre_wrap_len), delta);
                        self.copy(
                            WrappedIndex::from_arbitrary_number(delta),
                            WrappedIndex::zero(),
                            len - dst_pre_wrap_len,
                        );
                    }
                }
                (true, true, true) => {
                    debug_assert!(src_pre_wrap_len > dst_pre_wrap_len);
                    let delta = src_pre_wrap_len - dst_pre_wrap_len;
                    unsafe {
                        self.copy(
                            WrappedIndex::zero(),
                            WrappedIndex::from_arbitrary_number(delta),
                            len - src_pre_wrap_len,
                        );
                        self.copy(
                            WrappedIndex::from_arbitrary_number(self.capacity() - delta),
                            WrappedIndex::zero(),
                            delta,
                        );
                        self.copy(src, dst, dst_pre_wrap_len);
                    }
                }
            }
        }
        #[inline]
        unsafe fn copy_slice(&mut self, dst: WrappedIndex, src: &[T]) {
            debug_assert!(src.len() <= self.capacity());
            let head_room = self.capacity() - dst.as_index();
            if src.len() <= head_room {
                unsafe {
                    ptr::copy_nonoverlapping(src.as_ptr(), self.ptr().add(dst.as_index()), src.len());
                }
            } else {
                let (left, right) = src.split_at(head_room);
                unsafe {
                    ptr::copy_nonoverlapping(left.as_ptr(), self.ptr().add(dst.as_index()), left.len());
                    ptr::copy_nonoverlapping(right.as_ptr(), self.ptr(), right.len());
                }
            }
        }
        #[inline]
        unsafe fn copy_slice_reversed(&mut self, dst: WrappedIndex, src: &[T]) {
            unsafe fn copy_nonoverlapping_reversed<T>(src: *const T, dst: *mut T, count: usize) {
                for i in 0..count {
                    unsafe { ptr::copy_nonoverlapping(src.add(count - 1 - i), dst.add(i), 1) };
                }
            }
            debug_assert!(src.len() <= self.capacity());
            let head_room = self.capacity() - dst.as_index();
            if src.len() <= head_room {
                unsafe {
                    copy_nonoverlapping_reversed(
                        src.as_ptr(),
                        self.ptr().add(dst.as_index()),
                        src.len(),
                    );
                }
            } else {
                let (left, right) = src.split_at(src.len() - head_room);
                unsafe {
                    copy_nonoverlapping_reversed(
                        right.as_ptr(),
                        self.ptr().add(dst.as_index()),
                        right.len(),
                    );
                    copy_nonoverlapping_reversed(left.as_ptr(), self.ptr(), left.len());
                }
            }
        }
        #[inline]
        unsafe fn write_iter(
            &mut self,
            dst: WrappedIndex,
            iter: impl Iterator<Item = T>,
            written: &mut usize,
        ) {
            iter.enumerate().for_each(|(i, element)| unsafe {
                self.buffer_write(dst.add(i), element);
                *written += 1;
            });
        }
        unsafe fn write_iter_wrapping(
            &mut self,
            dst: WrappedIndex,
            mut iter: impl Iterator<Item = T>,
            len: usize,
        ) -> usize {
            struct Guard<'a, T, A: Allocator> {
                deque: &'a mut VecDeque<T, A>,
                written: usize,
            }
            impl<'a, T, A: Allocator> Drop for Guard<'a, T, A> {
                fn drop(&mut self) {
                    self.deque.len += self.written;
                }
            }
            let head_room = self.capacity() - dst.as_index();
            let mut guard = Guard { deque: self, written: 0 };
            if head_room >= len {
                unsafe { guard.deque.write_iter(dst, iter, &mut guard.written) };
            } else {
                unsafe {
                    guard.deque.write_iter(
                        dst,
                        iter.by_ref().take(head_room),
                        &mut guard.written,
                    );
                    guard.deque.write_iter(WrappedIndex::zero(), iter, &mut guard.written)
                };
            }
            guard.written
        }
        #[inline]
        unsafe fn handle_capacity_increase(&mut self, old_capacity: usize) {
            let new_capacity = self.capacity();
            debug_assert!(new_capacity >= old_capacity);
            if self.head <= old_capacity - self.len {
            } else {
                let head_len = old_capacity - self.head.as_index();
                let tail_len = self.len - head_len;
                if head_len > tail_len && new_capacity - old_capacity >= tail_len {
                    unsafe {
                        self.copy_nonoverlapping(
                            WrappedIndex::zero(),
                            WrappedIndex::from_arbitrary_number(old_capacity),
                            tail_len,
                        );
                    }
                } else {
                    let new_head = WrappedIndex::from_arbitrary_number(new_capacity - head_len);
                    unsafe {
                        self.copy(self.head, new_head, head_len);
                    }
                    self.head = new_head;
                }
            }
            debug_assert!(self.head < self.capacity() || self.capacity() == 0);
        }
        pub fn extract_if<F, R>(&mut self, range: R, filter: F) -> ExtractIf<'_, T, F, A>
        where
            F: FnMut(&mut T) -> bool,
            R: RangeBounds<usize>,
        {
            ExtractIf::new(self, filter, range)
        }
    }
    impl<T> VecDeque<T> {
        #[inline]
        pub const fn new() -> VecDeque<T> {
            VecDeque { head: WrappedIndex::zero(), len: 0, buf: RawVec::new() }
        }
        #[inline]
        pub fn with_capacity(capacity: usize) -> VecDeque<T> {
            Self::with_capacity_in(capacity, Global)
        }
        #[inline]
        pub fn try_with_capacity(capacity: usize) -> Result<VecDeque<T>, TryReserveError> {
            Ok(VecDeque {
                head: WrappedIndex::zero(),
                len: 0,
                buf: RawVec::try_with_capacity_in(capacity, Global)?,
            })
        }
    }
    impl<T, A: Allocator> VecDeque<T, A> {
        #[inline]
        pub const fn new_in(alloc: A) -> VecDeque<T, A> {
            VecDeque { head: WrappedIndex::zero(), len: 0, buf: RawVec::new_in(alloc) }
        }
        pub fn with_capacity_in(capacity: usize, alloc: A) -> VecDeque<T, A> {
            VecDeque {
                head: WrappedIndex::zero(),
                len: 0,
                buf: RawVec::with_capacity_in(capacity, alloc),
            }
        }
        #[inline]
        #[cfg(not(test))]
        pub(crate) unsafe fn from_contiguous_raw_parts_in(
            ptr: *mut T,
            initialized: Range<usize>,
            capacity: usize,
            alloc: A,
        ) -> Self {
            debug_assert!(initialized.start <= initialized.end);
            debug_assert!(initialized.end <= capacity);
            debug_assert!(initialized.start == 0 && capacity == 0 || initialized.start < capacity);
            unsafe {
                VecDeque {
                    head: WrappedIndex::from_arbitrary_number(initialized.start),
                    len: initialized.end.unchecked_sub(initialized.start),
                    buf: RawVec::from_raw_parts_in(ptr, capacity, alloc),
                }
            }
        }
        pub fn get(&self, index: usize) -> Option<&T> {
            if index < self.len {
                let idx = self.to_wrapped_index(index);
                unsafe { Some(&*self.ptr().add(idx.as_index())) }
            } else {
                None
            }
        }
        pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
            if index < self.len {
                let idx = self.to_wrapped_index(index);
                unsafe { Some(&mut *self.ptr().add(idx.as_index())) }
            } else {
                None
            }
        }
        pub fn swap(&mut self, i: usize, j: usize) {
            assert!(i < self.len());
            assert!(j < self.len());
            let ri = self.to_wrapped_index(i);
            let rj = self.to_wrapped_index(j);
            let ptr = self.ptr();
            let ptr_i = unsafe { ptr.add(ri.as_index()) };
            let ptr_j = unsafe { ptr.add(rj.as_index()) };
            if const { size_of::<T>() > 256 } {
                if ptr_i != ptr_j {
                    unsafe { ptr::swap_nonoverlapping(ptr_i, ptr_j, 1) };
                }
            } else {
                unsafe { ptr::swap(ptr_i, ptr_j) };
            }
        }
        #[inline]
        pub fn capacity(&self) -> usize {
            if T::IS_ZST { usize::MAX } else { self.buf.capacity() }
        }
        pub fn reserve_exact(&mut self, additional: usize) {
            let new_cap = self.len.checked_add(additional).expect("capacity overflow");
            let old_cap = self.capacity();
            if new_cap > old_cap {
                self.buf.reserve_exact(self.len, additional);
                unsafe {
                    self.handle_capacity_increase(old_cap);
                }
            }
        }
        pub fn reserve(&mut self, additional: usize) {
            let new_cap = self.len.checked_add(additional).expect("capacity overflow");
            let old_cap = self.capacity();
            if new_cap > old_cap {
                self.buf.reserve(self.len, additional);
                unsafe {
                    self.handle_capacity_increase(old_cap);
                }
            }
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            let new_cap =
                self.len.checked_add(additional).ok_or(TryReserveErrorKind::CapacityOverflow)?;
            let old_cap = self.capacity();
            if new_cap > old_cap {
                self.buf.try_reserve_exact(self.len, additional)?;
                unsafe {
                    self.handle_capacity_increase(old_cap);
                }
            }
            Ok(())
        }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            let new_cap =
                self.len.checked_add(additional).ok_or(TryReserveErrorKind::CapacityOverflow)?;
            let old_cap = self.capacity();
            if new_cap > old_cap {
                self.buf.try_reserve(self.len, additional)?;
                unsafe {
                    self.handle_capacity_increase(old_cap);
                }
            }
            Ok(())
        }
        pub fn shrink_to_fit(&mut self) {
            self.shrink_to(0);
        }
        pub fn shrink_to(&mut self, min_capacity: usize) {
            let target_cap = min_capacity.max(self.len);
            if T::IS_ZST || self.capacity() <= target_cap {
                return;
            }
            let tail_outside = (target_cap + 1..=self.capacity()).contains(&(self.head + self.len));
            let old_head = self.head;
            if self.len == 0 {
                self.head = WrappedIndex::zero();
            } else if self.head.as_index() >= target_cap && tail_outside {
                unsafe {
                    self.copy_nonoverlapping(self.head, WrappedIndex::zero(), self.len);
                }
                self.head = WrappedIndex::zero();
            } else if self.head < target_cap && tail_outside {
                let len = self.head + self.len - target_cap;
                unsafe {
                    self.copy_nonoverlapping(
                        WrappedIndex::from_arbitrary_number(target_cap),
                        WrappedIndex::zero(),
                        len,
                    );
                }
            } else if !self.is_contiguous() {
                let head_len = self.capacity() - self.head.as_index();
                let new_head = WrappedIndex::from_arbitrary_number(target_cap - head_len);
                unsafe {
                    self.copy(self.head, new_head, head_len);
                }
                self.head = new_head;
            }
            struct Guard<'a, T, A: Allocator> {
                deque: &'a mut VecDeque<T, A>,
                old_head: WrappedIndex,
                target_cap: usize,
            }
            impl<T, A: Allocator> Drop for Guard<'_, T, A> {
                #[cold]
                fn drop(&mut self) {
                    unsafe { self.deque.abort_shrink(self.old_head, self.target_cap) }
                }
            }
            let guard = Guard { deque: self, old_head, target_cap };
            guard.deque.buf.shrink_to_fit(target_cap);
            mem::forget(guard);
            debug_assert!(self.head < self.capacity() || self.capacity() == 0);
            debug_assert!(self.len <= self.capacity());
        }
        unsafe fn abort_shrink(&mut self, old_head: WrappedIndex, target_cap: usize) {
            if self.head <= target_cap - self.len {
                return;
            }
            let head_len = target_cap - self.head.as_index();
            let tail_len = self.len - head_len;
            if tail_len <= cmp::min(head_len, self.capacity() - target_cap) {
                unsafe {
                    self.copy_nonoverlapping(
                        WrappedIndex::zero(),
                        WrappedIndex::from_arbitrary_number(target_cap),
                        tail_len,
                    );
                }
            } else {
                unsafe {
                    self.copy(self.head, old_head, head_len);
                    self.head = old_head;
                }
            }
        }
        pub fn truncate(&mut self, len: usize) {
            if len >= self.len {
                return;
            }
            let (front, back) = self.as_mut_slices();
            unsafe {
                if len > front.len() {
                    let begin = len - front.len();
                    let drop_back = back.get_unchecked_mut(begin..) as *mut _;
                    self.len = len;
                    ptr::drop_in_place(drop_back);
                } else {
                    let drop_back = back as *mut _;
                    let drop_front = front.get_unchecked_mut(len..) as *mut _;
                    self.len = len;
                    let _back_dropper = Dropper(&mut *drop_back);
                    ptr::drop_in_place(drop_front);
                }
            }
        }
        pub fn retain_back(&mut self, len: usize) {
            if len >= self.len {
                return;
            }
            let (front, back) = self.as_mut_slices();
            unsafe {
                if len > back.len() {
                    let end = front.len() - (len - back.len());
                    let drop_front = front.get_unchecked_mut(..end) as *mut _;
                    self.head = self.head.add(end);
                    self.len = len;
                    ptr::drop_in_place(drop_front);
                } else {
                    let drop_front = front as *mut _;
                    let end = back.len() - len;
                    let drop_back = back.get_unchecked_mut(..end) as *mut _;
                    self.head = self.to_wrapped_index(self.len - len);
                    self.len = len;
                    let _back_dropper = Dropper(&mut *drop_back);
                    ptr::drop_in_place(drop_front);
                }
            }
        }
        pub fn truncate_to_range<R>(&mut self, range: R)
        where
            R: RangeBounds<usize>,
        {
            let Range { start, end } = slice::range(range, ..self.len);
            if start == 0 && end == self.len {
                return;
            } else if start == end {
                self.clear();
                return;
            } else if start == 0 {
                self.truncate(end);
                return;
            } else if end == self.len {
                self.retain_back(self.len - start);
                return;
            }
            let (front, back) = self.as_mut_slices();
            let flen = front.len();
            let blen = back.len();
            let fptr = front.as_mut_ptr();
            let bptr = back.as_mut_ptr();
            unsafe {
                let (drop_a, drop_b, drop_c) = if end <= flen {
                    let pre = ptr::slice_from_raw_parts_mut(fptr, start);
                    let mid = ptr::slice_from_raw_parts_mut(fptr.add(end), flen - end);
                    (pre, mid, Some(back as *mut [T]))
                } else if start >= flen {
                    let mid = ptr::slice_from_raw_parts_mut(bptr, start - flen);
                    let suf = ptr::slice_from_raw_parts_mut(bptr.add(end - flen), blen - (end - flen));
                    (front as *mut [T], mid, Some(suf))
                } else {
                    let pre = ptr::slice_from_raw_parts_mut(fptr, start);
                    let suf = ptr::slice_from_raw_parts_mut(bptr.add(end - flen), blen - (end - flen));
                    (pre, suf, None)
                };
                self.head = self.to_wrapped_index(start);
                self.len = end - start;
                match drop_c {
                    Some(c) => {
                        let _g_a = Dropper(&mut *drop_a);
                        let _g_b = Dropper(&mut *drop_b);
                        ptr::drop_in_place(c);
                    }
                    None => {
                        let _g_a = Dropper(&mut *drop_a);
                        ptr::drop_in_place(drop_b);
                    }
                }
            }
        }
        #[inline]
        pub fn allocator(&self) -> &A {
            self.buf.allocator()
        }
        pub fn iter(&self) -> Iter<'_, T> {
            let (a, b) = self.as_slices();
            Iter::new(a.iter(), b.iter())
        }
        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            let (a, b) = self.as_mut_slices();
            IterMut::new(a.iter_mut(), b.iter_mut())
        }
        #[inline]
        pub fn as_slices(&self) -> (&[T], &[T]) {
            let (a_range, b_range) = self.slice_ranges(.., self.len);
            unsafe { (&*self.buffer_range(a_range), &*self.buffer_range(b_range)) }
        }
        #[inline]
        pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
            let (a_range, b_range) = self.slice_ranges(.., self.len);
            unsafe { (&mut *self.buffer_range(a_range), &mut *self.buffer_range(b_range)) }
        }
        pub const fn len(&self) -> usize {
            self.len
        }
        pub const fn is_empty(&self) -> bool {
            self.len == 0
        }
        fn slice_ranges<R>(&self, range: R, len: usize) -> (Range<usize>, Range<usize>)
        where
            R: RangeBounds<usize>,
        {
            let Range { start, end } = slice::range(range, ..len);
            let len = end - start;
            if len == 0 {
                (0..0, 0..0)
            } else {
                let wrapped_start = self.to_wrapped_index(start);
                let head_len = self.capacity() - wrapped_start.as_index();
                if head_len >= len {
                    (wrapped_start.as_index()..wrapped_start + len, 0..0)
                } else {
                    let tail_len = len - head_len;
                    (wrapped_start.as_index()..self.capacity(), 0..tail_len)
                }
            }
        }
        #[inline]
        pub fn range<R>(&self, range: R) -> Iter<'_, T>
        where
            R: RangeBounds<usize>,
        {
            let (a_range, b_range) = self.slice_ranges(range, self.len);
            let (a, b) = unsafe { (&*self.buffer_range(a_range), &*self.buffer_range(b_range)) };
            Iter::new(a.iter(), b.iter())
        }
        #[inline]
        pub fn range_mut<R>(&mut self, range: R) -> IterMut<'_, T>
        where
            R: RangeBounds<usize>,
        {
            let (a_range, b_range) = self.slice_ranges(range, self.len);
            let (a, b) =
                unsafe { (&mut *self.buffer_range(a_range), &mut *self.buffer_range(b_range)) };
            IterMut::new(a.iter_mut(), b.iter_mut())
        }
        #[inline]
        pub fn drain<R>(&mut self, range: R) -> Drain<'_, T, A>
        where
            R: RangeBounds<usize>,
        {
            let Range { start, end } = slice::range(range, ..self.len);
            let drain_start = start;
            let drain_len = end - start;
            unsafe { Drain::new(self, drain_start, drain_len) }
        }
        pub fn splice<R, I>(&mut self, range: R, replace_with: I) -> Splice<'_, I::IntoIter, A>
        where
            R: RangeBounds<usize>,
            I: IntoIterator<Item = T>,
        {
            Splice { drain: self.drain(range), replace_with: replace_with.into_iter() }
        }
        #[expect(clippy::manual_clear, reason = "implements clear")]
        #[inline]
        pub fn clear(&mut self) {
            self.truncate(0);
            self.head = WrappedIndex::zero();
        }
        pub fn contains(&self, x: &T) -> bool
        where
            T: PartialEq<T>,
        {
            let (a, b) = self.as_slices();
            a.contains(x) || b.contains(x)
        }
        pub fn front(&self) -> Option<&T> {
            self.get(0)
        }
        pub fn front_mut(&mut self) -> Option<&mut T> {
            self.get_mut(0)
        }
        pub fn back(&self) -> Option<&T> {
            self.get(self.len.wrapping_sub(1))
        }
        pub fn back_mut(&mut self) -> Option<&mut T> {
            self.get_mut(self.len.wrapping_sub(1))
        }
        pub fn pop_front(&mut self) -> Option<T> {
            if self.is_empty() {
                None
            } else {
                let old_head = self.head;
                self.head = self.to_wrapped_index(1);
                self.len -= 1;
                unsafe {
                    crate::hint::assert_unchecked(self.len < self.capacity());
                    Some(self.buffer_read(old_head))
                }
            }
        }
        pub fn pop_back(&mut self) -> Option<T> {
            if self.is_empty() {
                None
            } else {
                self.len -= 1;
                unsafe {
                    crate::hint::assert_unchecked(self.len < self.capacity());
                    Some(self.buffer_read(self.to_wrapped_index(self.len)))
                }
            }
        }
        pub fn pop_front_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            let first = self.front_mut()?;
            if predicate(first) { self.pop_front() } else { None }
        }
        pub fn pop_back_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            let last = self.back_mut()?;
            if predicate(last) { self.pop_back() } else { None }
        }
        pub fn push_front(&mut self, value: T) {
            let _ = self.push_front_mut(value);
        }
        pub fn push_front_mut(&mut self, value: T) -> &mut T {
            if self.is_full() {
                self.grow();
            }
            self.head = self.wrap_sub(self.head, 1);
            self.len += 1;
            unsafe { self.buffer_write(self.head, value) }
        }
        pub fn push_back(&mut self, value: T) {
            let _ = self.push_back_mut(value);
        }
        pub fn push_back_mut(&mut self, value: T) -> &mut T {
            if self.is_full() {
                self.grow();
            }
            let len = self.len;
            self.len += 1;
            unsafe { self.buffer_write(self.to_wrapped_index(len), value) }
        }
        pub fn prepend<I: IntoIterator<Item = T, IntoIter: DoubleEndedIterator>>(&mut self, other: I) {
            self.extend_front(other.into_iter().rev())
        }
        pub fn extend_front<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            <Self as SpecExtendFront<T, I::IntoIter>>::spec_extend_front(self, iter.into_iter());
        }
        #[inline]
        fn is_contiguous(&self) -> bool {
            self.head <= self.capacity() - self.len
        }
        pub fn swap_remove_front(&mut self, index: usize) -> Option<T> {
            let length = self.len;
            if index < length && index != 0 {
                self.swap(index, 0);
            } else if index >= length {
                return None;
            }
            self.pop_front()
        }
        pub fn swap_remove_back(&mut self, index: usize) -> Option<T> {
            let length = self.len;
            if length > 0 && index < length - 1 {
                self.swap(index, length - 1);
            } else if index >= length {
                return None;
            }
            self.pop_back()
        }
        pub fn insert(&mut self, index: usize, value: T) {
            let _ = self.insert_mut(index, value);
        }
        pub fn insert_mut(&mut self, index: usize, value: T) -> &mut T {
            assert!(index <= self.len(), "index out of bounds");
            if self.is_full() {
                self.grow();
            }
            let k = self.len - index;
            if k < index {
                unsafe {
                    self.wrap_copy(self.to_wrapped_index(index), self.to_wrapped_index(index + 1), k);
                    self.len += 1;
                    self.buffer_write(self.to_wrapped_index(index), value)
                }
            } else {
                let old_head = self.head;
                self.head = self.wrap_sub(self.head, 1);
                unsafe {
                    self.wrap_copy(old_head, self.head, index);
                    self.len += 1;
                    self.buffer_write(self.to_wrapped_index(index), value)
                }
            }
        }
        pub fn remove(&mut self, index: usize) -> Option<T> {
            if self.len <= index {
                return None;
            }
            let wrapped_idx = self.to_wrapped_index(index);
            let elem = unsafe { Some(self.buffer_read(wrapped_idx)) };
            let k = self.len - index - 1;
            if k < index {
                unsafe { self.wrap_copy(self.wrap_add(wrapped_idx, 1), wrapped_idx, k) };
                self.len -= 1;
            } else {
                let old_head = self.head;
                self.head = self.to_wrapped_index(1);
                unsafe { self.wrap_copy(old_head, self.head, index) };
                self.len -= 1;
            }
            elem
        }
        #[inline]
        pub fn split_off(&mut self, at: usize) -> Self
        where
            A: Clone,
        {
            let len = self.len;
            assert!(at <= len, "`at` out of bounds");
            let other_len = len - at;
            let mut other = VecDeque::with_capacity_in(other_len, self.allocator().clone());
            let (first_half, second_half) = self.as_slices();
            let first_len = first_half.len();
            let second_len = second_half.len();
            unsafe {
                if at < first_len {
                    let amount_in_first = first_len - at;
                    ptr::copy_nonoverlapping(first_half.as_ptr().add(at), other.ptr(), amount_in_first);
                    ptr::copy_nonoverlapping(
                        second_half.as_ptr(),
                        other.ptr().add(amount_in_first),
                        second_len,
                    );
                } else {
                    let offset = at - first_len;
                    let amount_in_second = second_len - offset;
                    ptr::copy_nonoverlapping(
                        second_half.as_ptr().add(offset),
                        other.ptr(),
                        amount_in_second,
                    );
                }
            }
            self.len = at;
            other.len = other_len;
            other
        }
        #[inline]
        pub fn append(&mut self, other: &mut Self) {
            if T::IS_ZST {
                self.len = self.len.checked_add(other.len).expect("capacity overflow");
                other.len = 0;
                other.head = WrappedIndex::zero();
                return;
            }
            self.reserve(other.len);
            let (left, right) = other.as_slices();
            unsafe {
                self.copy_slice(self.to_wrapped_index(self.len), left);
                self.copy_slice(self.to_wrapped_index(self.len + left.len()), right);
            }
            self.len += other.len;
            other.len = 0;
            other.head = WrappedIndex::zero();
        }
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(&T) -> bool,
        {
            self.retain_mut(|elem| f(elem));
        }
        pub fn retain_mut<F>(&mut self, f: F)
        where
            F: FnMut(&mut T) -> bool,
        {
            let (buf, head, cap) = (self.ptr(), self.head.as_index(), self.capacity());
            let front_len = cmp::min(cap - head, self.len());
            unsafe { retain_raw::<false, _, _>(buf.add(head), front_len, buf, &mut self.len, f) }
        }
        #[inline(never)]
        fn grow(&mut self) {
            debug_assert!(self.is_full());
            let old_cap = self.capacity();
            self.buf.grow_one();
            unsafe {
                self.handle_capacity_increase(old_cap);
            }
            debug_assert!(!self.is_full());
        }
        pub fn resize_with(&mut self, new_len: usize, generator: impl FnMut() -> T) {
            let len = self.len;
            if new_len > len {
                self.extend(repeat_with(generator).take(new_len - len))
            } else {
                self.truncate(new_len);
            }
        }
        pub fn make_contiguous(&mut self) -> &mut [T] {
            if T::IS_ZST {
                self.head = WrappedIndex::zero();
            }
            if self.is_contiguous() {
                unsafe {
                    return slice::from_raw_parts_mut(self.ptr().add(self.head.as_index()), self.len);
                }
            }
            let &mut Self { head, len, .. } = self;
            let ptr = self.ptr();
            let cap = self.capacity();
            let free = cap - len;
            let head_len = cap - head.as_index();
            let tail = WrappedIndex::from_arbitrary_number(len - head_len);
            let tail_len = tail.as_index();
            if free >= head_len {
                unsafe {
                    self.copy(
                        WrappedIndex::zero(),
                        WrappedIndex::from_arbitrary_number(head_len),
                        tail_len,
                    );
                    self.copy_nonoverlapping(head, WrappedIndex::zero(), head_len);
                }
                self.head = WrappedIndex::zero();
            } else if free >= tail_len {
                unsafe {
                    self.copy(head, tail, head_len);
                    self.copy_nonoverlapping(WrappedIndex::zero(), tail.add(head_len), tail_len);
                }
                self.head = tail;
            } else {
                if head_len > tail_len {
                    unsafe {
                        if free != 0 {
                            self.copy(
                                WrappedIndex::zero(),
                                WrappedIndex::from_arbitrary_number(free),
                                tail_len,
                            );
                        }
                        let slice = &mut *self.buffer_range(free..self.capacity());
                        slice.rotate_left(tail_len);
                        self.head = WrappedIndex::from_arbitrary_number(free);
                    }
                } else {
                    unsafe {
                        if free != 0 {
                            self.copy(
                                self.head,
                                WrappedIndex::from_arbitrary_number(tail_len),
                                head_len,
                            );
                        }
                        let slice = &mut *self.buffer_range(0..self.len);
                        slice.rotate_right(head_len);
                        self.head = WrappedIndex::zero();
                    }
                }
            }
            unsafe { slice::from_raw_parts_mut(ptr.add(self.head.as_index()), self.len) }
        }
        pub fn rotate_left(&mut self, n: usize) {
            assert!(n <= self.len());
            let k = self.len - n;
            if n <= k {
                unsafe { self.rotate_left_inner(n) }
            } else {
                unsafe { self.rotate_right_inner(k) }
            }
        }
        pub fn rotate_right(&mut self, n: usize) {
            assert!(n <= self.len());
            let k = self.len - n;
            if n <= k {
                unsafe { self.rotate_right_inner(n) }
            } else {
                unsafe { self.rotate_left_inner(k) }
            }
        }
        unsafe fn rotate_left_inner(&mut self, mid: usize) {
            debug_assert!(mid * 2 <= self.len());
            unsafe {
                self.wrap_copy(self.head, self.to_wrapped_index(self.len), mid);
            }
            self.head = self.to_wrapped_index(mid);
        }
        unsafe fn rotate_right_inner(&mut self, k: usize) {
            debug_assert!(k * 2 <= self.len());
            self.head = self.wrap_sub(self.head, k);
            unsafe {
                self.wrap_copy(self.to_wrapped_index(self.len), self.head, k);
            }
        }
        #[inline]
        pub fn binary_search(&self, x: &T) -> Result<usize, usize>
        where
            T: Ord,
        {
            self.binary_search_by(|e| e.cmp(x))
        }
        pub fn binary_search_by<'a, F>(&'a self, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> Ordering,
        {
            let (front, back) = self.as_slices();
            let cmp_back = back.first().map(&mut f);
            if let Some(Ordering::Equal) = cmp_back {
                Ok(front.len())
            } else if let Some(Ordering::Less) = cmp_back {
                back.binary_search_by(f).map(|idx| idx + front.len()).map_err(|idx| idx + front.len())
            } else {
                front.binary_search_by(f)
            }
        }
        #[inline]
        pub fn binary_search_by_key<'a, B, F>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
        where
            F: FnMut(&'a T) -> B,
            B: Ord,
        {
            self.binary_search_by(|k| f(k).cmp(b))
        }
        pub fn partition_point<P>(&self, mut pred: P) -> usize
        where
            P: FnMut(&T) -> bool,
        {
            let (front, back) = self.as_slices();
            if let Some(true) = back.first().map(&mut pred) {
                back.partition_point(pred) + front.len()
            } else {
                front.partition_point(pred)
            }
        }
    }
    impl<T: Clone, A: Allocator> VecDeque<T, A> {
        pub fn resize(&mut self, new_len: usize, value: T) {
            if new_len > self.len() {
                let extra = new_len - self.len();
                self.extend(repeat_n(value, extra))
            } else {
                self.truncate(new_len);
            }
        }
        pub fn extend_from_within<R>(&mut self, src: R)
        where
            R: RangeBounds<usize>,
        {
            let range = slice::range(src, ..self.len());
            self.reserve(range.len());
            unsafe {
                self.spec_extend_from_within(range);
            }
        }
        pub fn prepend_from_within<R>(&mut self, src: R)
        where
            R: RangeBounds<usize>,
        {
            let range = slice::range(src, ..self.len());
            self.reserve(range.len());
            unsafe {
                self.spec_prepend_from_within(range);
            }
        }
    }
    trait SpecExtendFromWithin {
        unsafe fn spec_extend_from_within(&mut self, src: Range<usize>);
        unsafe fn spec_prepend_from_within(&mut self, src: Range<usize>);
    }
    impl<T: Clone, A: Allocator> SpecExtendFromWithin for VecDeque<T, A> {
        default unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
            let dst = self.len();
            let count = src.end - src.start;
            let src = src.start;
            let ranges = unsafe { self.nonoverlapping_ranges(src, dst, count, self.head) };
            for (src, dst, count) in ranges {
                for offset in 0..count {
                    unsafe { dst.add(offset).write((*src.add(offset)).clone()) };
                    self.len += 1;
                }
            }
        }
        default unsafe fn spec_prepend_from_within(&mut self, src: Range<usize>) {
            let dst = 0;
            let count = src.end - src.start;
            let src = src.start + count;
            let new_head = self.wrap_sub(self.head, count);
            let cap = self.capacity();
            let ranges = unsafe { self.nonoverlapping_ranges(src, dst, count, new_head) };
            let (src, dst, count) = ranges[1];
            for offset in (0..count).rev() {
                unsafe { dst.add(offset).write((*src.add(offset)).clone()) };
                self.head = unsafe { self.head.sub(1) };
                self.len += 1;
            }
            let (src, dst, count) = ranges[0];
            let mut iter = (0..count).rev();
            if let Some(offset) = iter.next() {
                unsafe { dst.add(offset).write((*src.add(offset)).clone()) };
                if self.head.is_zero() {
                    self.head = WrappedIndex::from_arbitrary_number(cap);
                }
                self.head = unsafe { self.head.sub(1) };
                self.len += 1;
                for offset in iter {
                    unsafe { dst.add(offset).write((*src.add(offset)).clone()) };
                    self.head = unsafe { self.head.sub(1) };
                    self.len += 1;
                }
            }
        }
    }
    impl<T: TrivialClone, A: Allocator> SpecExtendFromWithin for VecDeque<T, A> {
        unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
            let dst = self.len();
            let count = src.end - src.start;
            let src = src.start;
            let ranges = unsafe { self.nonoverlapping_ranges(src, dst, count, self.head) };
            for (src, dst, count) in ranges {
                unsafe { ptr::copy_nonoverlapping(src, dst, count) };
            }
            self.len += count;
        }
        unsafe fn spec_prepend_from_within(&mut self, src: Range<usize>) {
            let dst = 0;
            let count = src.end - src.start;
            let src = src.start + count;
            let new_head = self.wrap_sub(self.head, count);
            let ranges = unsafe { self.nonoverlapping_ranges(src, dst, count, new_head) };
            for (src, dst, count) in ranges {
                unsafe { ptr::copy_nonoverlapping(src, dst, count) };
            }
            self.head = new_head;
            self.len += count;
        }
    }
    use index::{WrappedIndex, wrap_index};
    mod index {
        use crate::cmp::Ordering;
        #[inline]
        pub(super) fn wrap_index(logical_index: usize, capacity: usize) -> WrappedIndex {
            debug_assert!(
                (logical_index == 0 && capacity == 0)
                    || logical_index < capacity
                    || (logical_index - capacity) < capacity
            );
            if logical_index >= capacity {
                WrappedIndex(logical_index - capacity)
            } else {
                WrappedIndex(logical_index)
            }
        }
        #[derive(Copy, Clone, Debug, PartialOrd, Ord, PartialEq, Eq)]
        #[repr(transparent)]
        pub(super) struct WrappedIndex(usize);
        impl WrappedIndex {
            #[inline(always)]
            pub(super) fn from_arbitrary_number(index: usize) -> Self {
                Self(index)
            }
            #[inline(always)]
            pub(super) unsafe fn add(self, offset: usize) -> Self {
                Self(self.0 + offset)
            }
            #[inline(always)]
            pub(super) unsafe fn sub(self, offset: usize) -> Self {
                debug_assert!(self.0 >= offset);
                Self(self.0 - offset)
            }
            #[inline(always)]
            pub(super) const fn zero() -> Self {
                Self(0)
            }
            #[inline(always)]
            pub(super) fn abs_diff(self, other: Self) -> usize {
                self.0.abs_diff(other.0)
            }
            #[inline(always)]
            pub(super) fn as_index(self) -> usize {
                self.0
            }
            #[inline(always)]
            pub(super) fn is_zero(self) -> bool {
                self.0 == 0
            }
        }
        impl crate::ops::Add<usize> for WrappedIndex {
            type Output = usize;
            #[inline(always)]
            fn add(self, rhs: usize) -> Self::Output {
                self.0 + rhs
            }
        }
        impl crate::fmt::Display for WrappedIndex {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                self.0.fmt(f)
            }
        }
        impl crate::cmp::PartialEq<usize> for WrappedIndex {
            #[inline(always)]
            fn eq(&self, other: &usize) -> bool {
                self.0.eq(other)
            }
        }
        impl crate::cmp::PartialOrd<usize> for WrappedIndex {
            #[inline(always)]
            fn partial_cmp(&self, other: &usize) -> Option<Ordering> {
                self.0.partial_cmp(other)
            }
        }
    }
    impl<T: PartialEq, A: Allocator> PartialEq for VecDeque<T, A> {
        fn eq(&self, other: &Self) -> bool {
            if self.len != other.len() {
                return false;
            }
            let (sa, sb) = self.as_slices();
            let (oa, ob) = other.as_slices();
            if sa.len() == oa.len() {
                sa == oa && sb == ob
            } else if sa.len() < oa.len() {
                let front = sa.len();
                let mid = oa.len() - front;
                let (oa_front, oa_mid) = oa.split_at(front);
                let (sb_mid, sb_back) = sb.split_at(mid);
                debug_assert_eq!(sa.len(), oa_front.len());
                debug_assert_eq!(sb_mid.len(), oa_mid.len());
                debug_assert_eq!(sb_back.len(), ob.len());
                sa == oa_front && sb_mid == oa_mid && sb_back == ob
            } else {
                let front = oa.len();
                let mid = sa.len() - front;
                let (sa_front, sa_mid) = sa.split_at(front);
                let (ob_mid, ob_back) = ob.split_at(mid);
                debug_assert_eq!(sa_front.len(), oa.len());
                debug_assert_eq!(sa_mid.len(), ob_mid.len());
                debug_assert_eq!(sb.len(), ob_back.len());
                sa_front == oa && sa_mid == ob_mid && sb == ob_back
            }
        }
    }
    impl<T: Eq, A: Allocator> Eq for VecDeque<T, A> {}
    __impl_slice_eq1! { [] VecDeque<T, A>, Vec<U, A>, }
    __impl_slice_eq1! { [] VecDeque<T, A>, &[U], }
    __impl_slice_eq1! { [] VecDeque<T, A>, &mut [U], }
    __impl_slice_eq1! { [const N: usize] VecDeque<T, A>, [U; N], }
    __impl_slice_eq1! { [const N: usize] VecDeque<T, A>, &[U; N], }
    __impl_slice_eq1! { [const N: usize] VecDeque<T, A>, &mut [U; N], }
    impl<T: PartialOrd, A: Allocator> PartialOrd for VecDeque<T, A> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            self.iter().partial_cmp(other.iter())
        }
    }
    impl<T: Ord, A: Allocator> Ord for VecDeque<T, A> {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            self.iter().cmp(other.iter())
        }
    }
    impl<T: Hash, A: Allocator> Hash for VecDeque<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len);
            self.iter().for_each(|elem| elem.hash(state));
        }
    }
    impl<T, A: Allocator> Index<usize> for VecDeque<T, A> {
        type Output = T;
        #[inline]
        fn index(&self, index: usize) -> &T {
            self.get(index).expect("out of bounds access")
        }
    }
    impl<T, A: Allocator> IndexMut<usize> for VecDeque<T, A> {
        #[inline]
        fn index_mut(&mut self, index: usize) -> &mut T {
            self.get_mut(index).expect("out of bounds access")
        }
    }
    impl<T> FromIterator<T> for VecDeque<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> VecDeque<T> {
            SpecFromIter::spec_from_iter(iter.into_iter())
        }
    }
    impl<T, A: Allocator> IntoIterator for VecDeque<T, A> {
        type Item = T;
        type IntoIter = IntoIter<T, A>;
        fn into_iter(self) -> IntoIter<T, A> {
            IntoIter::new(self)
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a VecDeque<T, A> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut VecDeque<T, A> {
        type Item = &'a mut T;
        type IntoIter = IterMut<'a, T>;
        fn into_iter(self) -> IterMut<'a, T> {
            self.iter_mut()
        }
    }
    impl<T, A: Allocator> Extend<T> for VecDeque<T, A> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            <Self as SpecExtend<T, I::IntoIter>>::spec_extend(self, iter.into_iter());
        }
        #[inline]
        fn extend_one(&mut self, elem: T) {
            self.push_back(elem);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
        #[inline]
        unsafe fn extend_one_unchecked(&mut self, item: T) {
            unsafe {
                self.push_unchecked(item);
            }
        }
    }
    impl<'a, T: 'a + Copy, A: Allocator> Extend<&'a T> for VecDeque<T, A> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.spec_extend(iter.into_iter());
        }
        #[inline]
        fn extend_one(&mut self, &elem: &'a T) {
            self.push_back(elem);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
        #[inline]
        unsafe fn extend_one_unchecked(&mut self, &item: &'a T) {
            unsafe {
                self.push_unchecked(item);
            }
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for VecDeque<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self.iter()).finish()
        }
    }
    impl<T, A: AllocatorNightly> From<Vec<T, A>> for VecDeque<T, A> {
        #[inline]
        fn from(other: Vec<T, A>) -> Self {
            let (ptr, len, cap, alloc) = other.into_raw_parts_with_allocator();
            Self {
                head: WrappedIndex::zero(),
                len,
                buf: unsafe { RawVec::from_raw_parts_in(ptr, cap, alloc) },
            }
        }
    }
    impl<T, A: Allocator> From<VecDeque<T, A>> for Vec<T, A> {
        fn from(mut other: VecDeque<T, A>) -> Self {
            other.make_contiguous();
            unsafe {
                let other = ManuallyDrop::new(other);
                let buf = other.buf.ptr();
                let len = other.len();
                let cap = other.capacity();
                let alloc = ptr::read(other.allocator());
                if !other.head.is_zero() {
                    ptr::copy(buf.add(other.head.as_index()), buf, len);
                }
                Vec::from_raw_parts_in(buf, len, cap, alloc)
            }
        }
    }
    impl<T, const N: usize> From<[T; N]> for VecDeque<T> {
        fn from(arr: [T; N]) -> Self {
            let mut deq = VecDeque::with_capacity(N);
            let arr = ManuallyDrop::new(arr);
            if !<T>::IS_ZST {
                unsafe {
                    ptr::copy_nonoverlapping(arr.as_ptr(), deq.ptr(), N);
                }
            }
            deq.head = WrappedIndex::zero();
            deq.len = N;
            deq
        }
    }
}
pub mod binary_heap {

    use crate::alloc::Allocator;
    use crate::iter::{FusedIterator, TrustedLen};
    use crate::mem::{self, ManuallyDrop, swap};
    use crate::num::NonZero;
    use crate::ops::{Deref, DerefMut};
    use crate::{fmt, ptr};
    use crate::alloc::{AllocatorNightly, Global};
    use crate::collections::TryReserveError;
    use crate::slice;
    #[cfg(not(test))]
    use crate::vec::{self, Vec};
    pub struct BinaryHeap<
        T,
    A: Allocator = Global,
    > {
        data: Vec<T, A>,
    }
    pub struct PeekMut<
        'a,
        T: 'a + Ord,
    A: Allocator = Global,
    > {
        heap: &'a mut BinaryHeap<T, A>,
        original_len: Option<NonZero<usize>>,
    }
    impl<T: Ord + fmt::Debug, A: Allocator> fmt::Debug for PeekMut<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("PeekMut").field(&self.heap.data[0]).finish()
        }
    }
    impl<T: Ord, A: Allocator> Drop for PeekMut<'_, T, A> {
        fn drop(&mut self) {
            if let Some(original_len) = self.original_len {
                unsafe { self.heap.data.set_len(original_len.get()) };
                unsafe { self.heap.sift_down(0) };
            }
        }
    }
    impl<T: Ord, A: Allocator> Deref for PeekMut<'_, T, A> {
        type Target = T;
        fn deref(&self) -> &T {
            debug_assert!(!self.heap.is_empty());
            unsafe { self.heap.data.get_unchecked(0) }
        }
    }
    impl<T: Ord, A: Allocator> DerefMut for PeekMut<'_, T, A> {
        fn deref_mut(&mut self) -> &mut T {
            debug_assert!(!self.heap.is_empty());
            let len = self.heap.len();
            if len > 1 {
                self.original_len = Some(unsafe { NonZero::new_unchecked(len) });
                unsafe { self.heap.data.set_len(1) };
            }
            unsafe { self.heap.data.get_unchecked_mut(0) }
        }
    }
    impl<'a, T: Ord, A: Allocator> PeekMut<'a, T, A> {
        pub fn refresh(&mut self) -> bool {
            if let Some(original_len) = self.original_len.take() {
                unsafe { self.heap.data.set_len(original_len.get()) };
                (unsafe { self.heap.sift_down(0) }) != 0
            } else {
                false
            }
        }
        pub fn pop(mut this: PeekMut<'a, T, A>) -> T {
            if let Some(original_len) = this.original_len.take() {
                unsafe { this.heap.data.set_len(original_len.get()) };
            }
            unsafe { this.heap.pop().unwrap_unchecked() }
        }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for BinaryHeap<T, A> {
        fn clone(&self) -> Self {
            BinaryHeap { data: self.data.clone() }
        }
        fn clone_from(&mut self, source: &Self) {
            if size_of::<A>() == 0 {
                self.data.clone_from(&source.data);
            } else {
                *self = source.clone();
            }
        }
    }
    impl<T> Default for BinaryHeap<T> {
        #[inline]
        fn default() -> BinaryHeap<T> {
            BinaryHeap::new()
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for BinaryHeap<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self.iter()).finish()
        }
    }
    struct RebuildOnDrop<
        'a,
        T: Ord,
    A: Allocator = Global,
    > {
        heap: &'a mut BinaryHeap<T, A>,
        rebuild_from: usize,
    }
    impl<T: Ord, A: Allocator> Drop for RebuildOnDrop<'_, T, A> {
        fn drop(&mut self) {
            self.heap.rebuild_tail(self.rebuild_from);
        }
    }
    impl<T> BinaryHeap<T> {
        pub const fn new() -> BinaryHeap<T> {
            BinaryHeap { data: vec![] }
        }
        pub fn with_capacity(capacity: usize) -> BinaryHeap<T> {
            BinaryHeap { data: Vec::with_capacity(capacity) }
        }
    }
    impl<T, A: Allocator> BinaryHeap<T, A> {
        pub const fn new_in(alloc: A) -> BinaryHeap<T, A> {
            BinaryHeap { data: Vec::new_in(alloc) }
        }
        pub fn with_capacity_in(capacity: usize, alloc: A) -> BinaryHeap<T, A> {
            BinaryHeap { data: Vec::with_capacity_in(capacity, alloc) }
        }
        pub unsafe fn from_raw_vec(vec: Vec<T, A>) -> BinaryHeap<T, A> {
            BinaryHeap { data: vec }
        }
    }
    impl<T: Ord, A: Allocator> BinaryHeap<T, A> {
        pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T, A>> {
            if self.is_empty() { None } else { Some(PeekMut { heap: self, original_len: None }) }
        }
        pub fn pop(&mut self) -> Option<T> {
            self.data.pop().map(|mut item| {
                if !self.is_empty() {
                    swap(&mut item, &mut self.data[0]);
                    unsafe { self.sift_down_to_bottom(0) };
                }
                item
            })
        }
        pub fn pop_if(&mut self, predicate: impl FnOnce(&T) -> bool) -> Option<T> {
            let first = self.peek()?;
            if predicate(first) { self.pop() } else { None }
        }
        pub fn push(&mut self, item: T) {
            let old_len = self.len();
            self.data.push(item);
            unsafe { self.sift_up(0, old_len) };
        }
        pub fn into_sorted_vec(mut self) -> Vec<T, A> {
            let mut end = self.len();
            while end > 1 {
                end -= 1;
                unsafe {
                    let ptr = self.data.as_mut_ptr();
                    ptr::swap(ptr, ptr.add(end));
                }
                unsafe { self.sift_down_range(0, end) };
            }
            self.into_vec()
        }
        unsafe fn sift_up(&mut self, start: usize, pos: usize) -> usize {
            let mut hole = unsafe { Hole::new(&mut self.data, pos) };
            while hole.pos() > start {
                let parent = (hole.pos() - 1) / 2;
                if hole.element() <= unsafe { hole.get(parent) } {
                    break;
                }
                unsafe { hole.move_to(parent) };
            }
            hole.pos()
        }
        unsafe fn sift_down_range(&mut self, pos: usize, end: usize) -> usize {
            let mut hole = unsafe { Hole::new(&mut self.data, pos) };
            let mut child = 2 * hole.pos() + 1;
            while child <= end.saturating_sub(2) {
                child += unsafe { hole.get(child) <= hole.get(child + 1) } as usize;
                if hole.element() >= unsafe { hole.get(child) } {
                    return hole.pos();
                }
                unsafe { hole.move_to(child) };
                child = 2 * hole.pos() + 1;
            }
            if child == end - 1 && hole.element() < unsafe { hole.get(child) } {
                unsafe { hole.move_to(child) };
            }
            hole.pos()
        }
        unsafe fn sift_down(&mut self, pos: usize) -> usize {
            let len = self.len();
            unsafe { self.sift_down_range(pos, len) }
        }
        unsafe fn sift_down_to_bottom(&mut self, mut pos: usize) {
            let end = self.len();
            let start = pos;
            let mut hole = unsafe { Hole::new(&mut self.data, pos) };
            let mut child = 2 * hole.pos() + 1;
            while child <= end.saturating_sub(2) {
                child += unsafe { hole.get(child) <= hole.get(child + 1) } as usize;
                unsafe { hole.move_to(child) };
                child = 2 * hole.pos() + 1;
            }
            if child == end - 1 {
                unsafe { hole.move_to(child) };
            }
            pos = hole.pos();
            drop(hole);
            unsafe { self.sift_up(start, pos) };
        }
        fn rebuild_tail(&mut self, start: usize) {
            if start == self.len() {
                return;
            }
            let tail_len = self.len() - start;
            #[inline(always)]
            fn log2_fast(x: usize) -> usize {
                (usize::BITS - x.leading_zeros() - 1) as usize
            }
            let better_to_rebuild = if start < tail_len {
                true
            } else if self.len() <= 2048 {
                2 * self.len() < tail_len * log2_fast(start)
            } else {
                2 * self.len() < tail_len * 11
            };
            if better_to_rebuild {
                self.rebuild();
            } else {
                for i in start..self.len() {
                    unsafe { self.sift_up(0, i) };
                }
            }
        }
        fn rebuild(&mut self) {
            let mut n = self.len() / 2;
            while n > 0 {
                n -= 1;
                unsafe { self.sift_down(n) };
            }
        }
        pub fn append(&mut self, other: &mut Self) {
            if size_of::<A>() == 0 && self.len() < other.len() {
                swap(self, other);
            }
            let start = self.data.len();
            self.data.append(&mut other.data);
            self.rebuild_tail(start);
        }
        #[inline]
        pub fn drain_sorted(&mut self) -> DrainSorted<'_, T, A> {
            DrainSorted { inner: self }
        }
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(&T) -> bool,
        {
            let mut guard = RebuildOnDrop { rebuild_from: self.len(), heap: self };
            let mut i = 0;
            guard.heap.data.retain(|e| {
                let keep = f(e);
                if !keep && i < guard.rebuild_from {
                    guard.rebuild_from = i;
                }
                i += 1;
                keep
            });
        }
    }
    impl<T, A: Allocator> BinaryHeap<T, A> {
        pub fn iter(&self) -> Iter<'_, T> {
            Iter { iter: self.data.iter() }
        }
        pub fn into_iter_sorted(self) -> IntoIterSorted<T, A> {
            IntoIterSorted { inner: self }
        }
        pub fn peek(&self) -> Option<&T> {
            self.data.get(0)
        }
        pub fn capacity(&self) -> usize {
            self.data.capacity()
        }
        pub fn reserve_exact(&mut self, additional: usize) {
            self.data.reserve_exact(additional);
        }
        pub fn reserve(&mut self, additional: usize) {
            self.data.reserve(additional);
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.data.try_reserve_exact(additional)
        }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.data.try_reserve(additional)
        }
        pub fn shrink_to_fit(&mut self) {
            self.data.shrink_to_fit();
        }
        #[inline]
        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.data.shrink_to(min_capacity)
        }
        pub fn as_slice(&self) -> &[T] {
            self.data.as_slice()
        }
        pub unsafe fn as_mut_slice(&mut self) -> &mut [T] {
            self.data.as_mut_slice()
        }
        pub fn into_vec(self) -> Vec<T, A> {
            self.into()
        }
        #[inline]
        pub fn allocator(&self) -> &A {
            self.data.allocator()
        }
        pub const fn len(&self) -> usize {
            self.data.len()
        }
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
        #[inline]
        pub fn drain(&mut self) -> Drain<'_, T, A>
        where
            A: AllocatorNightly,
        {
            Drain { iter: self.data.drain(..) }
        }
        pub fn clear(&mut self) {
            self.data.clear();
        }
    }
    struct Hole<'a, T: 'a> {
        data: &'a mut [T],
        elt: ManuallyDrop<T>,
        pos: usize,
    }
    impl<'a, T> Hole<'a, T> {
        #[inline]
        unsafe fn new(data: &'a mut [T], pos: usize) -> Self {
            debug_assert!(pos < data.len());
            let elt = unsafe { ptr::read(data.get_unchecked(pos)) };
            Hole { data, elt: ManuallyDrop::new(elt), pos }
        }
        #[inline]
        fn pos(&self) -> usize {
            self.pos
        }
        #[inline]
        fn element(&self) -> &T {
            &self.elt
        }
        #[inline]
        unsafe fn get(&self, index: usize) -> &T {
            debug_assert!(index != self.pos);
            debug_assert!(index < self.data.len());
            unsafe { self.data.get_unchecked(index) }
        }
        #[inline]
        unsafe fn move_to(&mut self, index: usize) {
            debug_assert!(index != self.pos);
            debug_assert!(index < self.data.len());
            let ptr = self.data.as_mut_ptr();
            unsafe {
                let index_ptr: *const _ = ptr.add(index);
                let hole_ptr = ptr.add(self.pos);
                ptr::copy_nonoverlapping(index_ptr, hole_ptr, 1);
            }
            self.pos = index;
        }
    }
    impl<T> Drop for Hole<'_, T> {
        #[inline]
        fn drop(&mut self) {
            let pos = self.pos;
            unsafe {
                ptr::copy_nonoverlapping(&*self.elt, self.data.get_unchecked_mut(pos), 1);
            }
        }
    }
    pub struct Iter<'a, T: 'a> {
        iter: slice::Iter<'a, T>,
    }
    impl<T> Default for Iter<'_, T> {
        fn default() -> Self {
            Iter { iter: Default::default() }
        }
    }
    impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter").field(&self.iter.as_slice()).finish()
        }
    }
    impl<T> Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { iter: self.iter.clone() }
        }
    }
    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = &'a T;
        #[inline]
        fn next(&mut self) -> Option<&'a T> {
            self.iter.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
        #[inline]
        fn last(self) -> Option<&'a T> {
            self.iter.last()
        }
    }
    impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
        #[inline]
        fn next_back(&mut self) -> Option<&'a T> {
            self.iter.next_back()
        }
    }
    impl<T> ExactSizeIterator for Iter<'_, T> {
    }
    impl<T> FusedIterator for Iter<'_, T> {}
    #[derive(Clone)]
    pub struct IntoIter<
        T,
    A: Allocator = Global,
    > {
        iter: vec::IntoIter<T, A>,
    }
    impl<T, A: Allocator> IntoIter<T, A> {
        pub fn allocator(&self) -> &A {
            self.iter.allocator()
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.iter.as_slice()).finish()
        }
    }
    impl<T, A: Allocator> Iterator for IntoIter<T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.iter.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back()
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {
    }
    impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}
    impl<T> Default for IntoIter<T> {
        fn default() -> Self {
            IntoIter { iter: Default::default() }
        }
    }
    #[cfg(not(test))]
    #[derive(Clone, Debug)]
    pub struct IntoIterSorted<
        T,
    A: Allocator = Global,
    > {
        inner: BinaryHeap<T, A>,
    }
    impl<T, A: Allocator> IntoIterSorted<T, A> {
        pub fn allocator(&self) -> &A {
            self.inner.allocator()
        }
    }
    impl<T: Ord, A: Allocator> Iterator for IntoIterSorted<T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.inner.pop()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let exact = self.inner.len();
            (exact, Some(exact))
        }
    }
    impl<T: Ord, A: Allocator> ExactSizeIterator for IntoIterSorted<T, A> {}
    impl<T: Ord, A: Allocator> FusedIterator for IntoIterSorted<T, A> {}
    unsafe impl<T: Ord, A: Allocator> TrustedLen for IntoIterSorted<T, A> {}
    #[derive(Debug)]
    pub struct Drain<
        'a,
        T: 'a,
    A: Allocator = Global,
    > {
        iter: vec::Drain<'a, T, A>,
    }
    impl<T, A: Allocator> Drain<'_, T, A> {
        pub fn allocator(&self) -> &A {
            self.iter.allocator()
        }
    }
    impl<T, A: Allocator> Iterator for Drain<'_, T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.iter.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for Drain<'_, T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back()
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for Drain<'_, T, A> {
    }
    impl<T, A: Allocator> FusedIterator for Drain<'_, T, A> {}
    #[derive(Debug)]
    pub struct DrainSorted<
        'a,
        T: Ord,
    A: Allocator = Global,
    > {
        inner: &'a mut BinaryHeap<T, A>,
    }
    impl<'a, T: Ord, A: Allocator> DrainSorted<'a, T, A> {
        pub fn allocator(&self) -> &A {
            self.inner.allocator()
        }
    }
    impl<'a, T: Ord, A: Allocator> Drop for DrainSorted<'a, T, A> {
        fn drop(&mut self) {
            struct DropGuard<'r, 'a, T: Ord, A: Allocator>(&'r mut DrainSorted<'a, T, A>);
            impl<'r, 'a, T: Ord, A: Allocator> Drop for DropGuard<'r, 'a, T, A> {
                fn drop(&mut self) {
                    while self.0.inner.pop().is_some() {}
                }
            }
            while let Some(item) = self.inner.pop() {
                let guard = DropGuard(self);
                drop(item);
                mem::forget(guard);
            }
        }
    }
    impl<T: Ord, A: Allocator> Iterator for DrainSorted<'_, T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.inner.pop()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let exact = self.inner.len();
            (exact, Some(exact))
        }
    }
    impl<T: Ord, A: Allocator> ExactSizeIterator for DrainSorted<'_, T, A> {}
    impl<T: Ord, A: Allocator> FusedIterator for DrainSorted<'_, T, A> {}
    unsafe impl<T: Ord, A: Allocator> TrustedLen for DrainSorted<'_, T, A> {}
    impl<T: Ord, A: AllocatorNightly> From<Vec<T, A>> for BinaryHeap<T, A> {
        fn from(vec: Vec<T, A>) -> BinaryHeap<T, A> {
            let mut heap = BinaryHeap { data: vec };
            heap.rebuild();
            heap
        }
    }
    impl<T: Ord, const N: usize> From<[T; N]> for BinaryHeap<T> {
        fn from(arr: [T; N]) -> Self {
            Self::from_iter(arr)
        }
    }
    impl<T, A: Allocator> From<BinaryHeap<T, A>> for Vec<T, A> {
        fn from(heap: BinaryHeap<T, A>) -> Vec<T, A> {
            heap.data
        }
    }
    impl<T: Ord> FromIterator<T> for BinaryHeap<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> BinaryHeap<T> {
            BinaryHeap::from(iter.into_iter().collect::<Vec<_>>())
        }
    }
    impl<T, A: Allocator> IntoIterator for BinaryHeap<T, A> {
        type Item = T;
        type IntoIter = IntoIter<T, A>;
        fn into_iter(self) -> IntoIter<T, A> {
            IntoIter { iter: self.data.into_iter() }
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a BinaryHeap<T, A> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }
    impl<T: Ord, A: Allocator> Extend<T> for BinaryHeap<T, A> {
        #[inline]
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            let guard = RebuildOnDrop { rebuild_from: self.len(), heap: self };
            guard.heap.data.extend(iter);
        }
        #[inline]
        fn extend_one(&mut self, item: T) {
            self.push(item);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
    }
    impl<'a, T: 'a + Ord + Copy, A: Allocator> Extend<&'a T> for BinaryHeap<T, A> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
        #[inline]
        fn extend_one(&mut self, &item: &'a T) {
            self.push(item);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
    }
}
pub mod linked_list {

    use crate::alloc::AllocatorClone;
    use crate::cmp::Ordering;
    use crate::hash::{Hash, Hasher};
    use crate::iter::{FusedIterator, TrustedLen};
    use crate::marker::PhantomData;
    use crate::ptr::NonNull;
    use crate::{fmt, mem};
    trait SpecExtend<I: IntoIterator> { fn spec_extend(&mut self, iter: I); }
    use crate::alloc::{Allocator, Global};
    use crate::boxed::Box;
    pub struct LinkedList<
        T,
    A: Allocator = Global,
    > {
        head: Option<NonNull<Node<T>>>,
        tail: Option<NonNull<Node<T>>>,
        len: usize,
        alloc: A,
        marker: PhantomData<Box<Node<T>, A>>,
    }
    struct Node<T> {
        next: Option<NonNull<Node<T>>>,
        prev: Option<NonNull<Node<T>>>,
        element: T,
    }
    pub struct Iter<'a, T: 'a> {
        head: Option<NonNull<Node<T>>>,
        tail: Option<NonNull<Node<T>>>,
        len: usize,
        marker: PhantomData<&'a Node<T>>,
    }
    impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Iter")
                .field(&*mem::ManuallyDrop::new(LinkedList {
                    head: self.head,
                    tail: self.tail,
                    len: self.len,
                    alloc: Global,
                    marker: PhantomData,
                }))
                .field(&self.len)
                .finish()
        }
    }
    impl<T> Clone for Iter<'_, T> {
        fn clone(&self) -> Self {
            Iter { ..*self }
        }
    }
    pub struct IterMut<'a, T: 'a> {
        head: Option<NonNull<Node<T>>>,
        tail: Option<NonNull<Node<T>>>,
        len: usize,
        marker: PhantomData<&'a mut Node<T>>,
    }
    impl<T: fmt::Debug> fmt::Debug for IterMut<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IterMut")
                .field(&*mem::ManuallyDrop::new(LinkedList {
                    head: self.head,
                    tail: self.tail,
                    len: self.len,
                    alloc: Global,
                    marker: PhantomData,
                }))
                .field(&self.len)
                .finish()
        }
    }
    #[derive(Clone)]
    pub struct IntoIter<
        T,
    A: Allocator = Global,
    > {
        list: LinkedList<T, A>,
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.list).finish()
        }
    }
    impl<T, A: Allocator> IntoIter<T, A> {
        #[inline]
        pub fn allocator(&self) -> &A {
            self.list.allocator()
        }
    }
    impl<T> Node<T> {
        fn new(element: T) -> Self {
            Node { next: None, prev: None, element }
        }
        fn into_element<A: Allocator>(self: Box<Self, A>) -> T {
            self.element
        }
    }
    impl<T, A: Allocator> LinkedList<T, A> {
        #[inline]
        unsafe fn push_front_node(&mut self, node: NonNull<Node<T>>) {
            unsafe {
                (*node.as_ptr()).next = self.head;
                (*node.as_ptr()).prev = None;
                let node = Some(node);
                match self.head {
                    None => self.tail = node,
                    Some(head) => (*head.as_ptr()).prev = node,
                }
                self.head = node;
                self.len += 1;
            }
        }
        #[inline]
        fn pop_front_node(&mut self) -> Option<Box<Node<T>, &A>> {
            self.head.map(|node| unsafe {
                let node = Box::from_raw_in(node.as_ptr(), &self.alloc);
                self.head = node.next;
                match self.head {
                    None => self.tail = None,
                    Some(head) => (*head.as_ptr()).prev = None,
                }
                self.len -= 1;
                node
            })
        }
        #[inline]
        unsafe fn push_back_node(&mut self, node: NonNull<Node<T>>) {
            unsafe {
                (*node.as_ptr()).next = None;
                (*node.as_ptr()).prev = self.tail;
                let node = Some(node);
                match self.tail {
                    None => self.head = node,
                    Some(tail) => (*tail.as_ptr()).next = node,
                }
                self.tail = node;
                self.len += 1;
            }
        }
        #[inline]
        fn pop_back_node(&mut self) -> Option<Box<Node<T>, &A>> {
            self.tail.map(|node| unsafe {
                let node = Box::from_raw_in(node.as_ptr(), &self.alloc);
                self.tail = node.prev;
                match self.tail {
                    None => self.head = None,
                    Some(tail) => (*tail.as_ptr()).next = None,
                }
                self.len -= 1;
                node
            })
        }
        #[inline]
        unsafe fn unlink_node(&mut self, mut node: NonNull<Node<T>>) {
            let node = unsafe { node.as_mut() };
            match node.prev {
                Some(prev) => unsafe { (*prev.as_ptr()).next = node.next },
                None => self.head = node.next,
            };
            match node.next {
                Some(next) => unsafe { (*next.as_ptr()).prev = node.prev },
                None => self.tail = node.prev,
            };
            self.len -= 1;
        }
        #[inline]
        unsafe fn splice_nodes(
            &mut self,
            existing_prev: Option<NonNull<Node<T>>>,
            existing_next: Option<NonNull<Node<T>>>,
            mut splice_start: NonNull<Node<T>>,
            mut splice_end: NonNull<Node<T>>,
            splice_length: usize,
        ) {
            if let Some(mut existing_prev) = existing_prev {
                unsafe {
                    existing_prev.as_mut().next = Some(splice_start);
                }
            } else {
                self.head = Some(splice_start);
            }
            if let Some(mut existing_next) = existing_next {
                unsafe {
                    existing_next.as_mut().prev = Some(splice_end);
                }
            } else {
                self.tail = Some(splice_end);
            }
            unsafe {
                splice_start.as_mut().prev = existing_prev;
                splice_end.as_mut().next = existing_next;
            }
            self.len += splice_length;
        }
        #[inline]
        fn detach_all_nodes(mut self) -> Option<(NonNull<Node<T>>, NonNull<Node<T>>, usize)> {
            let head = self.head.take();
            let tail = self.tail.take();
            let len = mem::replace(&mut self.len, 0);
            if let Some(head) = head {
                let tail = unsafe { tail.unwrap_unchecked() };
                Some((head, tail, len))
            } else {
                None
            }
        }
        #[inline]
        unsafe fn split_off_before_node(
            &mut self,
            split_node: Option<NonNull<Node<T>>>,
            at: usize,
        ) -> Self
        where
            A: AllocatorClone,
        {
            if let Some(mut split_node) = split_node {
                let first_part_head;
                let first_part_tail;
                unsafe {
                    first_part_tail = split_node.as_mut().prev.take();
                }
                if let Some(mut tail) = first_part_tail {
                    unsafe {
                        tail.as_mut().next = None;
                    }
                    first_part_head = self.head;
                } else {
                    first_part_head = None;
                }
                let first_part = LinkedList {
                    head: first_part_head,
                    tail: first_part_tail,
                    len: at,
                    alloc: self.alloc.clone(),
                    marker: PhantomData,
                };
                self.head = Some(split_node);
                self.len -= at;
                first_part
            } else {
                mem::replace(self, LinkedList::new_in(self.alloc.clone()))
            }
        }
        #[inline]
        unsafe fn split_off_after_node(
            &mut self,
            split_node: Option<NonNull<Node<T>>>,
            at: usize,
        ) -> Self
        where
            A: AllocatorClone,
        {
            if let Some(mut split_node) = split_node {
                let second_part_head;
                let second_part_tail;
                unsafe {
                    second_part_head = split_node.as_mut().next.take();
                }
                if let Some(mut head) = second_part_head {
                    unsafe {
                        head.as_mut().prev = None;
                    }
                    second_part_tail = self.tail;
                } else {
                    second_part_tail = None;
                }
                let second_part = LinkedList {
                    head: second_part_head,
                    tail: second_part_tail,
                    len: self.len - at,
                    alloc: self.alloc.clone(),
                    marker: PhantomData,
                };
                self.tail = Some(split_node);
                self.len = at;
                second_part
            } else {
                mem::replace(self, LinkedList::new_in(self.alloc.clone()))
            }
        }
    }
    impl<T> Default for LinkedList<T> {
        #[inline]
        fn default() -> Self {
            Self::new()
        }
    }
    impl<T> LinkedList<T> {
        #[inline]
        pub const fn new() -> Self {
            LinkedList { head: None, tail: None, len: 0, alloc: Global, marker: PhantomData }
        }
        pub fn append(&mut self, other: &mut Self) {
            match self.tail {
                None => mem::swap(self, other),
                Some(mut tail) => {
                    if let Some(mut other_head) = other.head.take() {
                        unsafe {
                            tail.as_mut().next = Some(other_head);
                            other_head.as_mut().prev = Some(tail);
                        }
                        self.tail = other.tail.take();
                        self.len += mem::replace(&mut other.len, 0);
                    }
                }
            }
        }
    }
    impl<T, A: Allocator> LinkedList<T, A> {
        #[inline]
        pub const fn new_in(alloc: A) -> Self {
            LinkedList { head: None, tail: None, len: 0, alloc, marker: PhantomData }
        }
        #[inline]
        pub const fn allocator(&self) -> &A {
            &self.alloc
        }
        #[inline]
        pub fn iter(&self) -> Iter<'_, T> {
            Iter { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
        }
        #[inline]
        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
        }
        #[inline]
        pub fn cursor_front(&self) -> Cursor<'_, T, A> {
            Cursor { index: 0, current: self.head, list: self }
        }
        #[inline]
        pub fn cursor_front_mut(&mut self) -> CursorMut<'_, T, A> {
            CursorMut { index: 0, current: self.head, list: self }
        }
        #[inline]
        pub fn cursor_back(&self) -> Cursor<'_, T, A> {
            Cursor { index: self.len.saturating_sub(1), current: self.tail, list: self }
        }
        #[inline]
        pub fn cursor_back_mut(&mut self) -> CursorMut<'_, T, A> {
            CursorMut { index: self.len.saturating_sub(1), current: self.tail, list: self }
        }
        #[inline]
        pub const fn is_empty(&self) -> bool {
            self.head.is_none()
        }
        #[inline]
        pub const fn len(&self) -> usize {
            self.len
        }
        #[inline]
        pub fn clear(&mut self) {
            drop(LinkedList {
                head: self.head.take(),
                tail: self.tail.take(),
                len: mem::take(&mut self.len),
                alloc: &self.alloc,
                marker: PhantomData,
            });
        }
        pub fn contains(&self, x: &T) -> bool
        where
            T: PartialEq<T>,
        {
            self.iter().any(|e| e == x)
        }
        #[inline]
        pub fn front(&self) -> Option<&T> {
            unsafe { self.head.as_ref().map(|node| &node.as_ref().element) }
        }
        #[inline]
        pub fn front_mut(&mut self) -> Option<&mut T> {
            unsafe { self.head.as_mut().map(|node| &mut node.as_mut().element) }
        }
        #[inline]
        pub fn back(&self) -> Option<&T> {
            unsafe { self.tail.as_ref().map(|node| &node.as_ref().element) }
        }
        #[inline]
        pub fn back_mut(&mut self) -> Option<&mut T> {
            unsafe { self.tail.as_mut().map(|node| &mut node.as_mut().element) }
        }
        pub fn push_front(&mut self, elt: T) {
            let _ = self.push_front_mut(elt);
        }
        pub fn push_front_mut(&mut self, elt: T) -> &mut T {
            let mut node =
                Box::into_non_null_with_allocator(Box::new_in(Node::new(elt), &self.alloc)).0;
            unsafe {
                self.push_front_node(node);
                &mut node.as_mut().element
            }
        }
        pub fn pop_front(&mut self) -> Option<T> {
            self.pop_front_node().map(Node::into_element)
        }
        pub fn push_back(&mut self, elt: T) {
            let _ = self.push_back_mut(elt);
        }
        pub fn push_back_mut(&mut self, elt: T) -> &mut T {
            let mut node =
                Box::into_non_null_with_allocator(Box::new_in(Node::new(elt), &self.alloc)).0;
            unsafe {
                self.push_back_node(node);
                &mut node.as_mut().element
            }
        }
        pub fn pop_back(&mut self) -> Option<T> {
            self.pop_back_node().map(Node::into_element)
        }
        pub fn split_off(&mut self, at: usize) -> LinkedList<T, A>
        where
            A: AllocatorClone,
        {
            let len = self.len();
            assert!(at <= len, "Cannot split off at a nonexistent index");
            if at == 0 {
                return mem::replace(self, Self::new_in(self.alloc.clone()));
            } else if at == len {
                return Self::new_in(self.alloc.clone());
            }
            let split_node = if at - 1 <= len - 1 - (at - 1) {
                let mut iter = self.iter_mut();
                for _ in 0..at - 1 {
                    iter.next();
                }
                iter.head
            } else {
                let mut iter = self.iter_mut();
                for _ in 0..len - 1 - (at - 1) {
                    iter.next_back();
                }
                iter.tail
            };
            unsafe { self.split_off_after_node(split_node, at) }
        }
        pub fn remove(&mut self, at: usize) -> T {
            let len = self.len();
            assert!(at < len, "Cannot remove at an index outside of the list bounds");
            let offset_from_end = len - at - 1;
            if at <= offset_from_end {
                let mut cursor = self.cursor_front_mut();
                for _ in 0..at {
                    cursor.move_next();
                }
                cursor.remove_current().unwrap()
            } else {
                let mut cursor = self.cursor_back_mut();
                for _ in 0..offset_from_end {
                    cursor.move_prev();
                }
                cursor.remove_current().unwrap()
            }
        }
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(&mut T) -> bool,
        {
            let mut cursor = self.cursor_front_mut();
            while let Some(node) = cursor.current() {
                if !f(node) {
                    cursor.remove_current().unwrap();
                } else {
                    cursor.move_next();
                }
            }
        }
        pub fn extract_if<F>(&mut self, filter: F) -> ExtractIf<'_, T, F, A>
        where
            F: FnMut(&mut T) -> bool,
        {
            let it = self.head;
            let old_len = self.len;
            ExtractIf { list: self, it, pred: filter, idx: 0, old_len }
        }
    }
    impl<T, A: Allocator> Drop for LinkedList<T, A> {
        fn drop(&mut self) {
            struct DropGuard<'a, T, A: Allocator>(&'a mut LinkedList<T, A>);
            impl<'a, T, A: Allocator> Drop for DropGuard<'a, T, A> {
                fn drop(&mut self) {
                    while self.0.pop_front_node().is_some() {}
                }
            }
            let guard = DropGuard(self);
            while guard.0.pop_front_node().is_some() {}
            mem::forget(guard);
        }
    }
    impl<'a, T> Iterator for Iter<'a, T> {
        type Item = &'a T;
        #[inline]
        fn next(&mut self) -> Option<&'a T> {
            if self.len == 0 {
                return None;
            }
            Some(unsafe {
                let node = &*self.head.unwrap_unchecked().as_ptr();
                self.len -= 1;
                self.head = node.next;
                &node.element
            })
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.len, Some(self.len))
        }
        #[inline]
        fn last(mut self) -> Option<&'a T> {
            self.next_back()
        }
    }
    impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
        #[inline]
        fn next_back(&mut self) -> Option<&'a T> {
            if self.len == 0 {
                return None;
            }
            Some(unsafe {
                let node = &*self.tail.unwrap_unchecked().as_ptr();
                self.len -= 1;
                self.tail = node.prev;
                &node.element
            })
        }
    }
    impl<T> ExactSizeIterator for Iter<'_, T> {}
    impl<T> FusedIterator for Iter<'_, T> {}
    unsafe impl<T> TrustedLen for Iter<'_, T> {}
    impl<T> Default for Iter<'_, T> {
        fn default() -> Self {
            Iter { head: None, tail: None, len: 0, marker: Default::default() }
        }
    }
    impl<'a, T> Iterator for IterMut<'a, T> {
        type Item = &'a mut T;
        #[inline]
        fn next(&mut self) -> Option<&'a mut T> {
            if self.len == 0 {
                return None;
            }
            Some(unsafe {
                let node = &mut *self.head.unwrap_unchecked().as_ptr();
                self.len -= 1;
                self.head = node.next;
                &mut node.element
            })
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.len, Some(self.len))
        }
        #[inline]
        fn last(mut self) -> Option<&'a mut T> {
            self.next_back()
        }
    }
    impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
        #[inline]
        fn next_back(&mut self) -> Option<&'a mut T> {
            if self.len == 0 {
                return None;
            }
            Some(unsafe {
                let node = &mut *self.tail.unwrap_unchecked().as_ptr();
                self.len -= 1;
                self.tail = node.prev;
                &mut node.element
            })
        }
    }
    impl<T> ExactSizeIterator for IterMut<'_, T> {}
    impl<T> FusedIterator for IterMut<'_, T> {}
    unsafe impl<T> TrustedLen for IterMut<'_, T> {}
    impl<T> Default for IterMut<'_, T> {
        fn default() -> Self {
            IterMut { head: None, tail: None, len: 0, marker: Default::default() }
        }
    }
    pub struct Cursor<
        'a,
        T: 'a,
    A: Allocator = Global,
    > {
        index: usize,
        current: Option<NonNull<Node<T>>>,
        list: &'a LinkedList<T, A>,
    }
    impl<T, A: Allocator> Clone for Cursor<'_, T, A> {
        fn clone(&self) -> Self {
            let Cursor { index, current, list } = *self;
            Cursor { index, current, list }
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for Cursor<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Cursor").field(&self.list).field(&self.index()).finish()
        }
    }
    pub struct CursorMut<
        'a,
        T: 'a,
    A: Allocator = Global,
    > {
        index: usize,
        current: Option<NonNull<Node<T>>>,
        list: &'a mut LinkedList<T, A>,
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for CursorMut<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("CursorMut").field(&self.list).field(&self.index()).finish()
        }
    }
    impl<'a, T, A: Allocator> Cursor<'a, T, A> {
        pub fn index(&self) -> Option<usize> {
            let _ = self.current?;
            Some(self.index)
        }
        pub fn move_next(&mut self) {
            match self.current.take() {
                None => {
                    self.current = self.list.head;
                    self.index = 0;
                }
                Some(current) => unsafe {
                    self.current = current.as_ref().next;
                    self.index += 1;
                },
            }
        }
        pub fn move_prev(&mut self) {
            match self.current.take() {
                None => {
                    self.current = self.list.tail;
                    self.index = self.list.len().saturating_sub(1);
                }
                Some(current) => unsafe {
                    self.current = current.as_ref().prev;
                    self.index = self.index.checked_sub(1).unwrap_or_else(|| self.list.len());
                },
            }
        }
        pub fn current(&self) -> Option<&'a T> {
            unsafe { self.current.map(|current| &(*current.as_ptr()).element) }
        }
        pub fn peek_next(&self) -> Option<&'a T> {
            unsafe {
                let next = match self.current {
                    None => self.list.head,
                    Some(current) => current.as_ref().next,
                };
                next.map(|next| &(*next.as_ptr()).element)
            }
        }
        pub fn peek_prev(&self) -> Option<&'a T> {
            unsafe {
                let prev = match self.current {
                    None => self.list.tail,
                    Some(current) => current.as_ref().prev,
                };
                prev.map(|prev| &(*prev.as_ptr()).element)
            }
        }
        pub fn front(&self) -> Option<&'a T> {
            self.list.front()
        }
        pub fn back(&self) -> Option<&'a T> {
            self.list.back()
        }
        #[inline(always)]
        pub fn as_list(&self) -> &'a LinkedList<T, A> {
            self.list
        }
    }
    impl<'a, T, A: Allocator> CursorMut<'a, T, A> {
        pub fn index(&self) -> Option<usize> {
            let _ = self.current?;
            Some(self.index)
        }
        pub fn move_next(&mut self) {
            match self.current.take() {
                None => {
                    self.current = self.list.head;
                    self.index = 0;
                }
                Some(current) => unsafe {
                    self.current = current.as_ref().next;
                    self.index += 1;
                },
            }
        }
        pub fn move_prev(&mut self) {
            match self.current.take() {
                None => {
                    self.current = self.list.tail;
                    self.index = self.list.len().saturating_sub(1);
                }
                Some(current) => unsafe {
                    self.current = current.as_ref().prev;
                    self.index = self.index.checked_sub(1).unwrap_or_else(|| self.list.len());
                },
            }
        }
        pub fn current(&mut self) -> Option<&mut T> {
            unsafe { self.current.map(|current| &mut (*current.as_ptr()).element) }
        }
        pub fn peek_next(&mut self) -> Option<&mut T> {
            unsafe {
                let next = match self.current {
                    None => self.list.head,
                    Some(current) => current.as_ref().next,
                };
                next.map(|next| &mut (*next.as_ptr()).element)
            }
        }
        pub fn peek_prev(&mut self) -> Option<&mut T> {
            unsafe {
                let prev = match self.current {
                    None => self.list.tail,
                    Some(current) => current.as_ref().prev,
                };
                prev.map(|prev| &mut (*prev.as_ptr()).element)
            }
        }
        pub fn as_cursor(&self) -> Cursor<'_, T, A> {
            Cursor { list: self.list, current: self.current, index: self.index }
        }
        #[inline(always)]
        pub fn as_list(&self) -> &LinkedList<T, A> {
            self.list
        }
    }
    impl<'a, T> CursorMut<'a, T> {
        pub fn splice_after(&mut self, list: LinkedList<T>) {
            let Some((splice_head, splice_tail, splice_len)) = list.detach_all_nodes() else {
                return;
            };
            unsafe {
                let node_next = match self.current {
                    None => self.list.head,
                    Some(node) => node.as_ref().next,
                };
                self.list.splice_nodes(self.current, node_next, splice_head, splice_tail, splice_len);
            }
            if self.current.is_none() {
                self.index = self.list.len;
            }
        }
        pub fn splice_before(&mut self, list: LinkedList<T>) {
            let (splice_head, splice_tail, splice_len) = match list.detach_all_nodes() {
                Some(parts) => parts,
                _ => return,
            };
            unsafe {
                let node_prev = match self.current {
                    None => self.list.tail,
                    Some(node) => node.as_ref().prev,
                };
                self.list.splice_nodes(node_prev, self.current, splice_head, splice_tail, splice_len);
            }
            self.index += splice_len;
        }
    }
    impl<'a, T, A: Allocator> CursorMut<'a, T, A> {
        pub fn insert_after(&mut self, item: T) {
            let spliced_node =
                Box::into_non_null_with_allocator(Box::new_in(Node::new(item), &self.list.alloc)).0;
            unsafe {
                let node_next = match self.current {
                    None => self.list.head,
                    Some(node) => node.as_ref().next,
                };
                self.list.splice_nodes(self.current, node_next, spliced_node, spliced_node, 1);
            }
            if self.current.is_none() {
                self.index = self.list.len;
            }
        }
        pub fn insert_before(&mut self, item: T) {
            let spliced_node =
                Box::into_non_null_with_allocator(Box::new_in(Node::new(item), &self.list.alloc)).0;
            unsafe {
                let node_prev = match self.current {
                    None => self.list.tail,
                    Some(node) => node.as_ref().prev,
                };
                self.list.splice_nodes(node_prev, self.current, spliced_node, spliced_node, 1);
            }
            self.index += 1;
        }
        pub fn remove_current(&mut self) -> Option<T> {
            let unlinked_node = self.current?;
            unsafe {
                self.current = unlinked_node.as_ref().next;
                self.list.unlink_node(unlinked_node);
                let unlinked_node = Box::from_raw_in(unlinked_node.as_ptr(), &self.list.alloc);
                Some(unlinked_node.element)
            }
        }
        pub fn remove_current_as_list(&mut self) -> Option<LinkedList<T, A>>
        where
            A: AllocatorClone,
        {
            let mut unlinked_node = self.current?;
            unsafe {
                self.current = unlinked_node.as_ref().next;
                self.list.unlink_node(unlinked_node);
                unlinked_node.as_mut().prev = None;
                unlinked_node.as_mut().next = None;
            }
            Some(LinkedList {
                head: Some(unlinked_node),
                tail: Some(unlinked_node),
                len: 1,
                alloc: self.list.alloc.clone(),
                marker: PhantomData,
            })
        }
        pub fn split_after(&mut self) -> LinkedList<T, A>
        where
            A: AllocatorClone,
        {
            let split_off_idx = if self.index == self.list.len { 0 } else { self.index + 1 };
            if self.index == self.list.len {
                self.index = 0;
            }
            unsafe { self.list.split_off_after_node(self.current, split_off_idx) }
        }
        pub fn split_before(&mut self) -> LinkedList<T, A>
        where
            A: AllocatorClone,
        {
            let split_off_idx = self.index;
            self.index = 0;
            unsafe { self.list.split_off_before_node(self.current, split_off_idx) }
        }
        pub fn push_front(&mut self, elt: T) {
            self.list.push_front(elt);
            self.index += 1;
        }
        pub fn push_back(&mut self, elt: T) {
            self.list.push_back(elt);
            if self.current().is_none() {
                self.index += 1;
            }
        }
        pub fn pop_front(&mut self) -> Option<T> {
            if self.list.is_empty() {
                None
            } else {
                if self.list.head == self.current {
                    self.move_next();
                }
                self.index = self.index.saturating_sub(1);
                self.list.pop_front()
            }
        }
        pub fn pop_back(&mut self) -> Option<T> {
            if self.list.is_empty() {
                None
            } else {
                if self.list.tail == self.current {
                    self.current = None;
                } else if self.current.is_none() {
                    self.index = self.list.len - 1;
                }
                self.list.pop_back()
            }
        }
        pub fn front(&self) -> Option<&T> {
            self.list.front()
        }
        pub fn front_mut(&mut self) -> Option<&mut T> {
            self.list.front_mut()
        }
        pub fn back(&self) -> Option<&T> {
            self.list.back()
        }
        pub fn back_mut(&mut self) -> Option<&mut T> {
            self.list.back_mut()
        }
    }
    pub struct ExtractIf<
        'a,
        T: 'a,
        F: 'a,
    A: Allocator = Global,
    > {
        list: &'a mut LinkedList<T, A>,
        it: Option<NonNull<Node<T>>>,
        pred: F,
        idx: usize,
        old_len: usize,
    }
    impl<T, F, A: Allocator> Iterator for ExtractIf<'_, T, F, A>
    where
        F: FnMut(&mut T) -> bool,
    {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            while let Some(mut node) = self.it {
                unsafe {
                    self.it = node.as_ref().next;
                    self.idx += 1;
                    if (self.pred)(&mut node.as_mut().element) {
                        self.list.unlink_node(node);
                        return Some(Box::from_raw_in(node.as_ptr(), &self.list.alloc).element);
                    }
                }
            }
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(self.old_len - self.idx))
        }
    }
    impl<T, F, A> fmt::Debug for ExtractIf<'_, T, F, A>
    where
        T: fmt::Debug,
        A: Allocator,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let peek = self.it.map(|node| unsafe { &node.as_ref().element });
            f.debug_struct("ExtractIf").field("peek", &peek).finish_non_exhaustive()
        }
    }
    impl<T, A: Allocator> Iterator for IntoIter<T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.list.pop_front()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.list.len, Some(self.list.len))
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.list.pop_back()
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {}
    impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}
    unsafe impl<T, A: Allocator> TrustedLen for IntoIter<T, A> {}
    impl<T> Default for IntoIter<T> {
        fn default() -> Self {
            LinkedList::new().into_iter()
        }
    }
    impl<T> FromIterator<T> for LinkedList<T> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            let mut list = Self::new();
            list.extend(iter);
            list
        }
    }
    impl<T, A: Allocator> IntoIterator for LinkedList<T, A> {
        type Item = T;
        type IntoIter = IntoIter<T, A>;
        #[inline]
        fn into_iter(self) -> IntoIter<T, A> {
            IntoIter { list: self }
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a LinkedList<T, A> {
        type Item = &'a T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut LinkedList<T, A> {
        type Item = &'a mut T;
        type IntoIter = IterMut<'a, T>;
        fn into_iter(self) -> IterMut<'a, T> {
            self.iter_mut()
        }
    }
    impl<T, A: Allocator> Extend<T> for LinkedList<T, A> {
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            <Self as SpecExtend<I>>::spec_extend(self, iter);
        }
        #[inline]
        fn extend_one(&mut self, elem: T) {
            self.push_back(elem);
        }
    }
    impl<I: IntoIterator, A: Allocator> SpecExtend<I> for LinkedList<I::Item, A> {
        default fn spec_extend(&mut self, iter: I) {
            iter.into_iter().for_each(move |elt| self.push_back(elt));
        }
    }
    impl<T> SpecExtend<LinkedList<T>> for LinkedList<T> {
        fn spec_extend(&mut self, ref mut other: LinkedList<T>) {
            self.append(other);
        }
    }
    impl<'a, T: 'a + Copy, A: Allocator> Extend<&'a T> for LinkedList<T, A> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
        #[inline]
        fn extend_one(&mut self, &elem: &'a T) {
            self.push_back(elem);
        }
    }
    impl<T: PartialEq, A: Allocator> PartialEq for LinkedList<T, A> {
        fn eq(&self, other: &Self) -> bool {
            self.len() == other.len() && self.iter().eq(other)
        }
        fn ne(&self, other: &Self) -> bool {
            self.len() != other.len() || self.iter().ne(other)
        }
    }
    impl<T: Eq, A: Allocator> Eq for LinkedList<T, A> {}
    impl<T: PartialOrd, A: Allocator> PartialOrd for LinkedList<T, A> {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            self.iter().partial_cmp(other)
        }
    }
    impl<T: Ord, A: Allocator> Ord for LinkedList<T, A> {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            self.iter().cmp(other)
        }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for LinkedList<T, A> {
        fn clone(&self) -> Self {
            let mut list = Self::new_in(self.alloc.clone());
            list.extend(self.iter().cloned());
            list
        }
        fn clone_from(&mut self, source: &Self) {
            let mut source_iter = source.iter();
            for elem in self.iter_mut() {
                let Some(source_elem) = source_iter.next() else {
                    break;
                };
                elem.clone_from(source_elem);
            }
            while self.len() > source.len() {
                self.pop_back();
            }
            if !(source_iter.len() == 0) {
                self.extend(source_iter.cloned());
            }
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for LinkedList<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(self).finish()
        }
    }
    impl<T: Hash, A: Allocator> Hash for LinkedList<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            for elt in self {
                elt.hash(state);
            }
        }
    }
    impl<T, const N: usize> From<[T; N]> for LinkedList<T> {
        fn from(arr: [T; N]) -> Self {
            Self::from_iter(arr)
        }
    }
    fn assert_covariance() {
        fn a<'a>(x: LinkedList<&'static str>) -> LinkedList<&'a str> {
            x
        }
        fn b<'i, 'a>(x: Iter<'i, &'static str>) -> Iter<'i, &'a str> {
            x
        }
        fn c<'a>(x: IntoIter<&'static str>) -> IntoIter<&'a str> {
            x
        }
    }
    unsafe impl<T: Send, A: Allocator + Send> Send for LinkedList<T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for LinkedList<T, A> {}
    unsafe impl<T: Sync> Send for Iter<'_, T> {}
    unsafe impl<T: Sync> Sync for Iter<'_, T> {}
    unsafe impl<T: Send> Send for IterMut<'_, T> {}
    unsafe impl<T: Sync> Sync for IterMut<'_, T> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Send for Cursor<'_, T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for Cursor<'_, T, A> {}
    unsafe impl<T: Send, A: Allocator + Send> Send for CursorMut<'_, T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for CursorMut<'_, T, A> {}
}
pub mod rc {

    use crate::any::Any;
    use crate::cell::Cell;
    use crate::clone::TrivialClone;
    use crate::clone::CloneToUninit;
    use crate::cmp::Ordering;
    use crate::hash::{Hash, Hasher};
    use crate::iter;
    use crate::marker::{PhantomData, Unsize};
    use crate::mem::{self, Alignment, ManuallyDrop};
    use crate::num::NonZeroUsize;
    use crate::ops::{CoerceUnsized, Deref, DerefMut, DispatchFromDyn, LegacyReceiver};
    use crate::pin::Pin;
    use crate::pin::PinSafePointer;
    use crate::ptr::{self, NonNull, drop_in_place};
    use crate::slice::from_raw_parts_mut;
    use crate::{borrow, fmt, hint, intrinsics};
    use crate::alloc::handle_alloc_error;
    use crate::alloc::{
        AllocError, Allocator, AllocatorClone, AllocatorNightly, Global, Layout, StaticAllocator,
    };
    use crate::borrow::{Cow, ToOwned};
    use crate::boxed::Box;
    use crate::string::String;
    use crate::vec::Vec;
    #[repr(C, align(2))]
    struct RcInner<#[rustc_assert_variance(covariant)] T: ?Sized> {
        strong: Cell<usize>,
        weak: Cell<usize>,
        value: T,
    }
    fn rc_inner_layout_for_value_layout(layout: Layout) -> Layout {
        Layout::new::<RcInner<()>>()
            .extend(layout)
            .unwrap_or_else(|_| panic!("capacity overflow"))
            .0
            .pad_to_align()
    }
    pub struct Rc<
    T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<RcInner<T>>,
        phantom: PhantomData<RcInner<T>>,
        alloc: A,
    }
    impl<T: ?Sized, A: Allocator> !Send for Rc<T, A> {}
    impl<T: ?Sized, A: Allocator> !Sync for Rc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Rc<U, A>> for Rc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Rc<U>> for Rc<T> {}
    impl<T: ?Sized> Rc<T> {
        #[inline]
        unsafe fn from_inner(ptr: NonNull<RcInner<T>>) -> Self {
            unsafe { Self::from_inner_in(ptr, Global) }
        }
        #[inline]
        unsafe fn from_ptr(ptr: *mut RcInner<T>) -> Self {
            unsafe { Self::from_inner(NonNull::new_unchecked(ptr)) }
        }
    }
    impl<T: ?Sized, A: Allocator> Rc<T, A> {
        #[inline(always)]
        fn inner(&self) -> &RcInner<T> {
            unsafe { self.ptr.as_ref() }
        }
        #[inline]
        fn into_inner_with_allocator(this: Self) -> (NonNull<RcInner<T>>, A) {
            let this = mem::ManuallyDrop::new(this);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
        #[inline]
        unsafe fn from_inner_in(ptr: NonNull<RcInner<T>>, alloc: A) -> Self {
            Self { ptr, phantom: PhantomData, alloc }
        }
        #[inline]
        unsafe fn from_ptr_in(ptr: *mut RcInner<T>, alloc: A) -> Self {
            unsafe { Self::from_inner_in(NonNull::new_unchecked(ptr), alloc) }
        }
        #[inline(never)]
        unsafe fn drop_slow(&mut self) {
            let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };
            unsafe {
                ptr::drop_in_place(&mut (*self.ptr.as_ptr()).value);
            }
        }
    }
    impl<T> Rc<T> {
        pub fn new(value: T) -> Rc<T> {
            unsafe {
                Self::from_inner(Box::into_non_null(Box::new(RcInner {
                    strong: Cell::new(1),
                    weak: Cell::new(1),
                    value,
                })))
            }
        }
        pub fn new_cyclic<F>(data_fn: F) -> Rc<T>
        where
            F: FnOnce(&Weak<T>) -> T,
        {
            Self::new_cyclic_in(data_fn, Global)
        }
        pub fn new_uninit() -> Rc<mem::MaybeUninit<T>> {
            unsafe {
                Rc::from_ptr(Rc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate(layout),
                    <*mut u8>::cast,
                ))
            }
        }
        pub fn new_zeroed() -> Rc<mem::MaybeUninit<T>> {
            unsafe {
                Rc::from_ptr(Rc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate_zeroed(layout),
                    <*mut u8>::cast,
                ))
            }
        }
        pub fn try_new(value: T) -> Result<Rc<T>, AllocError> {
            unsafe {
                Ok(Self::from_inner(Box::into_non_null(Box::try_new(RcInner {
                    strong: Cell::new(1),
                    weak: Cell::new(1),
                    value,
                })?)))
            }
        }
        pub fn try_new_uninit() -> Result<Rc<mem::MaybeUninit<T>>, AllocError> {
            unsafe {
                Ok(Rc::from_ptr(Rc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate(layout),
                    <*mut u8>::cast,
                )?))
            }
        }
        pub fn try_new_zeroed() -> Result<Rc<mem::MaybeUninit<T>>, AllocError> {
            unsafe {
                Ok(Rc::from_ptr(Rc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate_zeroed(layout),
                    <*mut u8>::cast,
                )?))
            }
        }
        pub fn pin(value: T) -> Pin<Rc<T>> {
            unsafe { Pin::new_unchecked(Rc::new(value)) }
        }
    }
    impl<T, A: Allocator> Rc<T, A> {
        #[inline]
        pub fn new_in(value: T, alloc: A) -> Rc<T, A> {
            match Self::try_new_in(value, alloc) {
                Ok(m) => m,
                Err(_) => handle_alloc_error(Layout::new::<RcInner<T>>()),
            }
        }
        #[inline]
        pub fn new_uninit_in(alloc: A) -> Rc<mem::MaybeUninit<T>, A> {
            unsafe {
                Rc::from_ptr_in(
                    Rc::allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate(layout),
                        <*mut u8>::cast,
                    ),
                    alloc,
                )
            }
        }
        #[inline]
        pub fn new_zeroed_in(alloc: A) -> Rc<mem::MaybeUninit<T>, A> {
            unsafe {
                Rc::from_ptr_in(
                    Rc::allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate_zeroed(layout),
                        <*mut u8>::cast,
                    ),
                    alloc,
                )
            }
        }
        pub fn new_cyclic_in<F>(data_fn: F, alloc: A) -> Rc<T, A>
        where
            F: FnOnce(&Weak<T, A>) -> T,
        {
            let (uninit_ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
                RcInner {
                    strong: Cell::new(0),
                    weak: Cell::new(1),
                    value: mem::MaybeUninit::<T>::uninit(),
                },
                alloc,
            ));
            let init_ptr: NonNull<RcInner<T>> = uninit_ptr.cast();
            let weak = Weak { ptr: init_ptr, alloc };
            let data = data_fn(&weak);
            unsafe {
                let inner = init_ptr.as_ptr();
                ptr::write(&raw mut (*inner).value, data);
                let prev_value = (*inner).strong.get();
                debug_assert_eq!(prev_value, 0, "No prior strong references should exist");
                (*inner).strong.set(1);
                let alloc = weak.into_raw_with_allocator().1;
                Rc::from_inner_in(init_ptr, alloc)
            }
        }
        #[inline]
        pub fn try_new_in(value: T, alloc: A) -> Result<Self, AllocError> {
            let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
                RcInner { strong: Cell::new(1), weak: Cell::new(1), value },
                alloc,
            )?);
            Ok(unsafe { Self::from_inner_in(ptr, alloc) })
        }
        #[inline]
        pub fn try_new_uninit_in(alloc: A) -> Result<Rc<mem::MaybeUninit<T>, A>, AllocError> {
            unsafe {
                Ok(Rc::from_ptr_in(
                    Rc::try_allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate(layout),
                        <*mut u8>::cast,
                    )?,
                    alloc,
                ))
            }
        }
        #[inline]
        pub fn try_new_zeroed_in(alloc: A) -> Result<Rc<mem::MaybeUninit<T>, A>, AllocError> {
            unsafe {
                Ok(Rc::from_ptr_in(
                    Rc::try_allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate_zeroed(layout),
                        <*mut u8>::cast,
                    )?,
                    alloc,
                ))
            }
        }
        #[inline]
        pub fn pin_in(value: T, alloc: A) -> Pin<Self>
        where
            A: StaticAllocator,
        {
            unsafe { Pin::new_unchecked(Rc::new_in(value, alloc)) }
        }
        #[inline]
        pub fn try_unwrap(this: Self) -> Result<T, Self> {
            if Rc::strong_count(&this) == 1 {
                let this = ManuallyDrop::new(this);
                let val: T = unsafe { ptr::read(&**this) };
                let alloc: A = unsafe { ptr::read(&this.alloc) };
                this.inner().dec_strong();
                let _weak = Weak { ptr: this.ptr, alloc };
                Ok(val)
            } else {
                Err(this)
            }
        }
        #[inline]
        pub fn into_inner(this: Self) -> Option<T> {
            Rc::try_unwrap(this).ok()
        }
        pub fn map<U>(this: Self, f: impl FnOnce(&T) -> U) -> Rc<U, A> {
            if size_of::<T>() == size_of::<U>()
                && align_of::<T>() == align_of::<U>()
                && Rc::is_unique(&this)
            {
                unsafe {
                    let (ptr, alloc) = Rc::into_raw_with_allocator(this);
                    let value = ptr.read();
                    let mut allocation = Rc::from_raw_in(ptr.cast::<mem::MaybeUninit<U>>(), alloc);
                    Rc::get_mut_unchecked(&mut allocation).write(f(&value));
                    allocation.assume_init()
                }
            } else {
                let output = f(&*this);
                let (ptr, alloc) = Rc::into_raw_with_allocator(this);
                unsafe { Rc::decrement_strong_count_in(ptr, &alloc) }
                Rc::new_in(output, alloc)
            }
        }
    }
    impl<T> Rc<[T]> {
        pub fn new_uninit_slice(len: usize) -> Rc<[mem::MaybeUninit<T>]> {
            unsafe { Rc::from_ptr(Rc::allocate_for_slice(len)) }
        }
        pub fn new_zeroed_slice(len: usize) -> Rc<[mem::MaybeUninit<T>]> {
            unsafe {
                Rc::from_ptr(Rc::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| Global.allocate_zeroed(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[mem::MaybeUninit<T>]>,
                ))
            }
        }
    }
    impl<T, A: Allocator> Rc<[T], A> {
        #[inline]
        pub fn new_uninit_slice_in(len: usize, alloc: A) -> Rc<[mem::MaybeUninit<T>], A> {
            unsafe { Rc::from_ptr_in(Rc::allocate_for_slice_in(len, &alloc), alloc) }
        }
        #[inline]
        pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Rc<[mem::MaybeUninit<T>], A> {
            unsafe {
                Rc::from_ptr_in(
                    Rc::allocate_for_layout(
                        Layout::array::<T>(len).unwrap(),
                        |layout| alloc.allocate_zeroed(layout),
                        |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[mem::MaybeUninit<T>]>,
                    ),
                    alloc,
                )
            }
        }
        #[inline]
        pub fn into_array<const N: usize>(self) -> Result<Rc<[T; N], A>, Self> {
            if self.len() == N {
                let (ptr, alloc) = Self::into_raw_with_allocator(self);
                let ptr = ptr as *const [T; N];
                let me = unsafe { Rc::from_raw_in(ptr, alloc) };
                Ok(me)
            } else {
                Err(self)
            }
        }
    }
    impl<T, A: Allocator> Rc<mem::MaybeUninit<T>, A> {
        #[inline]
        pub unsafe fn assume_init(self) -> Rc<T, A> {
            let (ptr, alloc) = Rc::into_inner_with_allocator(self);
            unsafe { Rc::from_inner_in(ptr.cast(), alloc) }
        }
    }
    impl<T: ?Sized + CloneToUninit> Rc<T> {
        pub fn clone_from_ref(value: &T) -> Rc<T> {
            Rc::clone_from_ref_in(value, Global)
        }
        pub fn try_clone_from_ref(value: &T) -> Result<Rc<T>, AllocError> {
            Rc::try_clone_from_ref_in(value, Global)
        }
    }
    impl<T: ?Sized + CloneToUninit, A: Allocator> Rc<T, A> {
        pub fn clone_from_ref_in(value: &T, alloc: A) -> Rc<T, A> {
            let mut in_progress: UniqueRcUninit<T, A> = UniqueRcUninit::new(value, alloc);
            unsafe {
                value.clone_to_uninit(in_progress.data_ptr().cast());
                in_progress.into_rc()
            }
        }
        pub fn try_clone_from_ref_in(value: &T, alloc: A) -> Result<Rc<T, A>, AllocError> {
            let mut in_progress: UniqueRcUninit<T, A> = UniqueRcUninit::try_new(value, alloc)?;
            let initialized_clone = unsafe {
                value.clone_to_uninit(in_progress.data_ptr().cast());
                in_progress.into_rc()
            };
            Ok(initialized_clone)
        }
    }
    impl<T, A: Allocator> Rc<[mem::MaybeUninit<T>], A> {
        #[inline]
        pub unsafe fn assume_init(self) -> Rc<[T], A> {
            let (ptr, alloc) = Rc::into_inner_with_allocator(self);
            unsafe { Rc::from_ptr_in(ptr.as_ptr() as _, alloc) }
        }
    }
    impl<T: ?Sized> Rc<T> {
        #[inline]
        pub unsafe fn from_raw(ptr: *const T) -> Self {
            unsafe { Self::from_raw_in(ptr, Global) }
        }
        #[lint::never_returns_null_ptr]
        pub fn into_raw(this: Self) -> *const T {
            let this = ManuallyDrop::new(this);
            Self::as_ptr(&*this)
        }
        #[inline]
        pub unsafe fn increment_strong_count(ptr: *const T) {
            unsafe { Self::increment_strong_count_in(ptr, Global) }
        }
        #[inline]
        pub unsafe fn decrement_strong_count(ptr: *const T) {
            unsafe { Self::decrement_strong_count_in(ptr, Global) }
        }
        #[inline]
        pub unsafe fn strong_count_from_raw(ptr: *const T) -> usize {
            let offset = unsafe { data_offset(ptr) };
            let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };
            unsafe { (*rc_ptr).strong.get() }
        }
    }
    impl<T: ?Sized, A: Allocator> Rc<T, A> {
        #[inline]
        pub fn allocator(this: &Self) -> &A {
            &this.alloc
        }
        pub fn into_raw_with_allocator(this: Self) -> (*const T, A) {
            let this = mem::ManuallyDrop::new(this);
            let ptr = Self::as_ptr(&this);
            let alloc = unsafe { ptr::read(&this.alloc) };
            (ptr, alloc)
        }
        #[lint::never_returns_null_ptr]
        pub fn as_ptr(this: &Self) -> *const T {
            let ptr: *mut RcInner<T> = NonNull::as_ptr(this.ptr);
            unsafe { &raw mut (*ptr).value }
        }
        pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
            let offset = unsafe { data_offset(ptr) };
            let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };
            unsafe { Self::from_ptr_in(rc_ptr, alloc) }
        }
        pub fn downgrade(this: &Self) -> Weak<T, A>
        where
            A: AllocatorClone,
        {
            this.inner().inc_weak();
            debug_assert!(!is_dangling(this.ptr.as_ptr()));
            Weak { ptr: this.ptr, alloc: this.alloc.clone() }
        }
        #[inline]
        pub fn weak_count(this: &Self) -> usize {
            this.inner().weak() - 1
        }
        #[inline]
        pub fn strong_count(this: &Self) -> usize {
            this.inner().strong()
        }
        #[inline]
        pub unsafe fn increment_strong_count_in(ptr: *const T, alloc: A)
        where
            A: AllocatorClone,
        {
            let rc = unsafe { mem::ManuallyDrop::new(Rc::<T, A>::from_raw_in(ptr, alloc)) };
            let _rc_clone: mem::ManuallyDrop<_> = rc.clone();
        }
        #[inline]
        pub unsafe fn decrement_strong_count_in(ptr: *const T, alloc: A) {
            unsafe { drop(Rc::from_raw_in(ptr, alloc)) };
        }
        #[inline]
        pub fn is_unique(this: &Self) -> bool {
            Rc::weak_count(this) == 0 && Rc::strong_count(this) == 1
        }
        #[inline]
        pub fn get_mut(this: &mut Self) -> Option<&mut T> {
            if Rc::is_unique(this) { unsafe { Some(Rc::get_mut_unchecked(this)) } } else { None }
        }
        #[inline]
        pub unsafe fn get_mut_unchecked(this: &mut Self) -> &mut T {
            unsafe { &mut (*this.ptr.as_ptr()).value }
        }
        #[inline]
        pub fn ptr_eq(this: &Self, other: &Self) -> bool {
            ptr::addr_eq(this.ptr.as_ptr(), other.ptr.as_ptr())
        }
    }
    impl<T: ?Sized + CloneToUninit, A: AllocatorClone> Rc<T, A> {
        #[inline]
        pub fn make_mut(this: &mut Self) -> &mut T {
            let size_of_val = size_of_val::<T>(&**this);
            if Rc::strong_count(this) != 1 {
                *this = Rc::clone_from_ref_in(&**this, this.alloc.clone());
            } else if Rc::weak_count(this) != 0 {
                let mut in_progress: UniqueRcUninit<T, A> =
                    UniqueRcUninit::new(&**this, this.alloc.clone());
                unsafe {
                    ptr::copy_nonoverlapping(
                        ptr::from_ref(&**this).cast::<u8>(),
                        in_progress.data_ptr().cast::<u8>(),
                        size_of_val,
                    );
                    this.inner().dec_strong();
                    this.inner().dec_weak();
                    let _alloc = ptr::read(&this.alloc);
                    ptr::write(this, in_progress.into_rc());
                }
            }
            unsafe { &mut this.ptr.as_mut().value }
        }
    }
    impl<T: Clone, A: Allocator> Rc<T, A> {
        #[inline]
        pub fn unwrap_or_clone(this: Self) -> T {
            Rc::try_unwrap(this).unwrap_or_else(|rc| (*rc).clone())
        }
    }
    impl<A: Allocator> Rc<dyn Any, A> {
        #[inline]
        pub fn downcast<T: Any>(self) -> Result<Rc<T, A>, Self> {
            if (*self).is::<T>() {
                unsafe {
                    let (ptr, alloc) = Rc::into_inner_with_allocator(self);
                    Ok(Rc::from_inner_in(ptr.cast(), alloc))
                }
            } else {
                Err(self)
            }
        }
        #[inline]
        pub unsafe fn downcast_unchecked<T: Any>(self) -> Rc<T, A> {
            unsafe {
                let (ptr, alloc) = Rc::into_inner_with_allocator(self);
                Rc::from_inner_in(ptr.cast(), alloc)
            }
        }
    }
    impl<T: ?Sized> Rc<T> {
        unsafe fn allocate_for_layout(
            value_layout: Layout,
            allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
            mem_to_rc_inner: impl FnOnce(*mut u8) -> *mut RcInner<T>,
        ) -> *mut RcInner<T> {
            let layout = rc_inner_layout_for_value_layout(value_layout);
            unsafe {
                Rc::try_allocate_for_layout(value_layout, allocate, mem_to_rc_inner)
                    .unwrap_or_else(|_| handle_alloc_error(layout))
            }
        }
        #[inline]
        unsafe fn try_allocate_for_layout(
            value_layout: Layout,
            allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
            mem_to_rc_inner: impl FnOnce(*mut u8) -> *mut RcInner<T>,
        ) -> Result<*mut RcInner<T>, AllocError> {
            let layout = rc_inner_layout_for_value_layout(value_layout);
            let ptr = allocate(layout)?;
            let inner = mem_to_rc_inner(ptr.as_non_null_ptr().as_ptr());
            unsafe {
                debug_assert_eq!(Layout::for_value_raw(inner), layout);
                (&raw mut (*inner).strong).write(Cell::new(1));
                (&raw mut (*inner).weak).write(Cell::new(1));
            }
            Ok(inner)
        }
    }
    impl<T: ?Sized, A: Allocator> Rc<T, A> {
        unsafe fn allocate_for_ptr_in(ptr: *const T, alloc: &A) -> *mut RcInner<T> {
            unsafe {
                Rc::<T>::allocate_for_layout(
                    Layout::for_value_raw(ptr),
                    |layout| alloc.allocate(layout),
                    |mem| mem.with_metadata_of(ptr as *const RcInner<T>),
                )
            }
        }
        fn from_box_in(src: Box<T, A>) -> Rc<T, A> {
            let value_size = size_of_val(&*src);
            unsafe {
                let ptr = Self::allocate_for_ptr_in(&*src, Box::allocator(&src));
                ptr::copy_nonoverlapping(
                    (&raw const *src) as *const u8,
                    (&raw mut (*ptr).value) as *mut u8,
                    value_size,
                );
                let (bptr, alloc) = Box::into_raw_with_allocator(src);
                let src = Box::from_raw_in(bptr as *mut mem::ManuallyDrop<T>, &alloc);
                drop(src);
                Self::from_ptr_in(ptr, alloc)
            }
        }
    }
    impl<T> Rc<[T]> {
        unsafe fn allocate_for_slice(len: usize) -> *mut RcInner<[T]> {
            unsafe {
                Self::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| Global.allocate(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[T]>,
                )
            }
        }
        unsafe fn copy_from_slice(v: &[T]) -> Rc<[T]> {
            unsafe {
                let ptr = Self::allocate_for_slice(v.len());
                ptr::copy_nonoverlapping(v.as_ptr(), (&raw mut (*ptr).value) as *mut T, v.len());
                Self::from_ptr(ptr)
            }
        }
        unsafe fn from_iter_exact(iter: impl Iterator<Item = T>, len: usize) -> Rc<[T]> {
            struct Guard<T> {
                mem: NonNull<u8>,
                elems: *mut T,
                layout: Layout,
                n_elems: usize,
            }
            impl<T> Drop for Guard<T> {
                fn drop(&mut self) {
                    unsafe {
                        let slice = from_raw_parts_mut(self.elems, self.n_elems);
                        ptr::drop_in_place(slice);
                        Global.deallocate(self.mem, self.layout);
                    }
                }
            }
            unsafe {
                let ptr = Self::allocate_for_slice(len);
                let mem = ptr as *mut _ as *mut u8;
                let layout = Layout::for_value_raw(ptr);
                let elems = (&raw mut (*ptr).value) as *mut T;
                let mut guard = Guard { mem: NonNull::new_unchecked(mem), elems, layout, n_elems: 0 };
                for (i, item) in iter.enumerate() {
                    ptr::write(elems.add(i), item);
                    guard.n_elems += 1;
                }
                mem::forget(guard);
                Self::from_ptr(ptr)
            }
        }
    }
    impl<T, A: Allocator> Rc<[T], A> {
        #[inline]
        unsafe fn allocate_for_slice_in(len: usize, alloc: &A) -> *mut RcInner<[T]> {
            unsafe {
                Rc::<[T]>::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| alloc.allocate(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[T]>,
                )
            }
        }
    }
    trait RcFromSlice<T> {
        fn from_slice(slice: &[T]) -> Self;
    }
    impl<T: Clone> RcFromSlice<T> for Rc<[T]> {
        #[inline]
        default fn from_slice(v: &[T]) -> Self {
            unsafe { Self::from_iter_exact(v.iter().cloned(), v.len()) }
        }
    }
    impl<T: TrivialClone> RcFromSlice<T> for Rc<[T]> {
        #[inline]
        fn from_slice(v: &[T]) -> Self {
            unsafe { Rc::copy_from_slice(v) }
        }
    }
    impl<T: ?Sized, A: Allocator> Deref for Rc<T, A> {
        type Target = T;
        #[inline(always)]
        fn deref(&self) -> &T {
            &self.inner().value
        }
    }
    unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for Rc<T, A> {}
    unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for UniqueRc<T, A> {}
    impl<T: ?Sized> LegacyReceiver for Rc<T> {}
    impl<T: ?Sized, A: Allocator> Drop for Rc<T, A> {
        #[inline]
        fn drop(&mut self) {
            self.inner().dec_strong();
            if self.inner().strong() == 0 {
                unsafe {
                    self.drop_slow();
                }
            }
        }
    }
    impl<T: ?Sized, A: AllocatorClone> Clone for Rc<T, A> {
        #[inline]
        fn clone(&self) -> Self {
            self.inner().inc_strong();
            unsafe { Self::from_inner_in(self.ptr, self.alloc.clone()) }
        }
    }
    impl<T: Default> Default for Rc<T> {
        #[inline]
        fn default() -> Self {
            unsafe {
                Self::from_inner(Box::into_non_null(Box::write(
                    Box::new_uninit(),
                    RcInner { strong: Cell::new(1), weak: Cell::new(1), value: T::default() },
                )))
            }
        }
    }
    impl Default for Rc<str> {
        #[inline]
        fn default() -> Self {
            let rc = Rc::<[u8]>::default();
            unsafe { Rc::from_raw(Rc::into_raw(rc) as *const str) }
        }
    }
    impl<T> Default for Rc<[T]> {
        #[inline]
        fn default() -> Self {
            let arr: [T; 0] = [];
            Rc::from(arr)
        }
    }
    impl<T> Default for Pin<Rc<T>>
    where
        T: ?Sized,
        Rc<T>: Default,
    {
        #[inline]
        fn default() -> Self {
            unsafe { Pin::new_unchecked(Rc::<T>::default()) }
        }
    }
    trait RcEqIdent<T: ?Sized + PartialEq, A: Allocator> {
        fn eq(&self, other: &Rc<T, A>) -> bool;
        fn ne(&self, other: &Rc<T, A>) -> bool;
    }
    impl<T: ?Sized + PartialEq, A: Allocator> RcEqIdent<T, A> for Rc<T, A> {
        #[inline]
        default fn eq(&self, other: &Rc<T, A>) -> bool {
            **self == **other
        }
        #[inline]
        default fn ne(&self, other: &Rc<T, A>) -> bool {
            **self != **other
        }
    }
    #[unsafe(rustc_allow_lifetime_dependent_specialization)]
    pub(crate) trait MarkerEq: PartialEq<Self> {}
    impl<T: ?Sized + Eq> MarkerEq for T {}
    impl<T: ?Sized + MarkerEq, A: Allocator> RcEqIdent<T, A> for Rc<T, A> {
        #[inline]
        fn eq(&self, other: &Rc<T, A>) -> bool {
            ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) || **self == **other
        }
        #[inline]
        fn ne(&self, other: &Rc<T, A>) -> bool {
            !ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) && **self != **other
        }
    }
    impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Rc<T, A> {
        #[inline]
        fn eq(&self, other: &Rc<T, A>) -> bool {
            RcEqIdent::eq(self, other)
        }
        #[inline]
        fn ne(&self, other: &Rc<T, A>) -> bool {
            RcEqIdent::ne(self, other)
        }
    }
    impl<T: ?Sized + Eq, A: Allocator> Eq for Rc<T, A> {}
    impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Rc<T, A> {
        #[inline(always)]
        fn partial_cmp(&self, other: &Rc<T, A>) -> Option<Ordering> {
            (**self).partial_cmp(&**other)
        }
        #[inline(always)]
        fn lt(&self, other: &Rc<T, A>) -> bool {
            **self < **other
        }
        #[inline(always)]
        fn le(&self, other: &Rc<T, A>) -> bool {
            **self <= **other
        }
        #[inline(always)]
        fn gt(&self, other: &Rc<T, A>) -> bool {
            **self > **other
        }
        #[inline(always)]
        fn ge(&self, other: &Rc<T, A>) -> bool {
            **self >= **other
        }
    }
    impl<T: ?Sized + Ord, A: Allocator> Ord for Rc<T, A> {
        #[inline]
        fn cmp(&self, other: &Rc<T, A>) -> Ordering {
            (**self).cmp(&**other)
        }
    }
    impl<T: ?Sized + Hash, A: Allocator> Hash for Rc<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }
    impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for Rc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for Rc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized, A: Allocator> fmt::Pointer for Rc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&(&raw const **self), f)
        }
    }
    impl<T> From<T> for Rc<T> {
        fn from(t: T) -> Self {
            Rc::new(t)
        }
    }
    impl<T, const N: usize> From<[T; N]> for Rc<[T]> {
        #[inline]
        fn from(v: [T; N]) -> Rc<[T]> {
            Rc::<[T; N]>::from(v)
        }
    }
    impl<T: Clone> From<&[T]> for Rc<[T]> {
        #[inline]
        fn from(v: &[T]) -> Rc<[T]> {
            <Self as RcFromSlice<T>>::from_slice(v)
        }
    }
    impl<T: Clone> From<&mut [T]> for Rc<[T]> {
        #[inline]
        fn from(v: &mut [T]) -> Rc<[T]> {
            Rc::from(&*v)
        }
    }
    impl From<&str> for Rc<str> {
        #[inline]
        fn from(v: &str) -> Rc<str> {
            let rc = Rc::<[u8]>::from(v.as_bytes());
            unsafe { Rc::from_raw(Rc::into_raw(rc) as *const str) }
        }
    }
    impl From<&mut str> for Rc<str> {
        #[inline]
        fn from(v: &mut str) -> Rc<str> {
            Rc::from(&*v)
        }
    }
    impl From<String> for Rc<str> {
        #[inline]
        fn from(v: String) -> Rc<str> {
            Rc::from(&v[..])
        }
    }
    impl<T: ?Sized, A: AllocatorNightly> From<Box<T, A>> for Rc<T, A> {
        #[inline]
        fn from(v: Box<T, A>) -> Rc<T, A> {
            Rc::from_box_in(v)
        }
    }
    impl<T, A: AllocatorNightly> From<Vec<T, A>> for Rc<[T], A> {
        #[inline]
        fn from(v: Vec<T, A>) -> Rc<[T], A> {
            unsafe {
                let (vec_ptr, len, cap, alloc) = v.into_raw_parts_with_allocator();
                let rc_ptr = Self::allocate_for_slice_in(len, &alloc);
                ptr::copy_nonoverlapping(vec_ptr, (&raw mut (*rc_ptr).value) as *mut T, len);
                let _ = Vec::from_raw_parts_in(vec_ptr, 0, cap, &alloc);
                Self::from_ptr_in(rc_ptr, alloc)
            }
        }
    }
    impl<'a, B> From<Cow<'a, B>> for Rc<B>
    where
        B: ToOwned + ?Sized,
        Rc<B>: From<&'a B> + From<B::Owned>,
    {
        #[inline]
        fn from(cow: Cow<'a, B>) -> Rc<B> {
            match cow {
                Cow::Borrowed(s) => Rc::from(s),
                Cow::Owned(s) => Rc::from(s),
            }
        }
    }
    impl From<Rc<str>> for Rc<[u8]> {
        #[inline]
        fn from(rc: Rc<str>) -> Self {
            unsafe { Rc::from_raw(Rc::into_raw(rc) as *const [u8]) }
        }
    }
    impl<T, A: Allocator, const N: usize> TryFrom<Rc<[T], A>> for Rc<[T; N], A> {
        type Error = Rc<[T], A>;
        fn try_from(boxed_slice: Rc<[T], A>) -> Result<Self, Self::Error> {
            if boxed_slice.len() == N {
                let (ptr, alloc) = Rc::into_inner_with_allocator(boxed_slice);
                Ok(unsafe { Rc::from_inner_in(ptr.cast(), alloc) })
            } else {
                Err(boxed_slice)
            }
        }
    }
    impl<T> FromIterator<T> for Rc<[T]> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            ToRcSlice::to_rc_slice(iter.into_iter())
        }
    }
    trait ToRcSlice<T>: Iterator<Item = T> + Sized {
        fn to_rc_slice(self) -> Rc<[T]>;
    }
    impl<T, I: Iterator<Item = T>> ToRcSlice<T> for I {
        default fn to_rc_slice(self) -> Rc<[T]> {
            self.collect::<Vec<T>>().into()
        }
    }
    impl<T, I: iter::TrustedLen<Item = T>> ToRcSlice<T> for I {
        fn to_rc_slice(self) -> Rc<[T]> {
            let (low, high) = self.size_hint();
            if let Some(high) = high {
                debug_assert_eq!(
                    low,
                    high,
                    "TrustedLen iterator's size hint is not exact: {:?}",
                    (low, high)
                );
                unsafe { Rc::from_iter_exact(self, low) }
            } else {
                panic!("capacity overflow");
            }
        }
    }
    pub struct Weak<
        T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<RcInner<T>>,
        alloc: A,
    }
    impl<T: ?Sized, A: Allocator> !Send for Weak<T, A> {}
    impl<T: ?Sized, A: Allocator> !Sync for Weak<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Weak<U, A>> for Weak<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Weak<U>> for Weak<T> {}
    impl<T> Weak<T> {
        #[inline]
        pub const fn new() -> Weak<T> {
            Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc: Global }
        }
    }
    impl<T, A: Allocator> Weak<T, A> {
        #[inline]
        pub fn new_in(alloc: A) -> Weak<T, A> {
            Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc }
        }
    }
    pub(crate) fn is_dangling<T: ?Sized>(ptr: *const T) -> bool {
        (ptr.cast::<()>()).addr() == usize::MAX
    }
    struct WeakInner<'a> {
        weak: &'a Cell<usize>,
        strong: &'a Cell<usize>,
    }
    impl<T: ?Sized> Weak<T> {
        #[inline]
        pub unsafe fn from_raw(ptr: *const T) -> Self {
            unsafe { Self::from_raw_in(ptr, Global) }
        }
        pub fn into_raw(self) -> *const T {
            mem::ManuallyDrop::new(self).as_ptr()
        }
    }
    impl<T: ?Sized, A: Allocator> Weak<T, A> {
        #[inline]
        pub fn allocator(&self) -> &A {
            &self.alloc
        }
        pub fn as_ptr(&self) -> *const T {
            let ptr: *mut RcInner<T> = NonNull::as_ptr(self.ptr);
            if is_dangling(ptr) {
                ptr as *const T
            } else {
                unsafe { &raw mut (*ptr).value }
            }
        }
        #[inline]
        pub fn into_raw_with_allocator(self) -> (*const T, A) {
            let this = mem::ManuallyDrop::new(self);
            let result = this.as_ptr();
            let alloc = unsafe { ptr::read(&this.alloc) };
            (result, alloc)
        }
        #[inline]
        pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
            let ptr = if is_dangling(ptr) {
                ptr as *mut RcInner<T>
            } else {
                let offset = unsafe { data_offset(ptr) };
                unsafe { ptr.byte_sub(offset) as *mut RcInner<T> }
            };
            Weak { ptr: unsafe { NonNull::new_unchecked(ptr) }, alloc }
        }
        pub fn upgrade(&self) -> Option<Rc<T, A>>
        where
            A: AllocatorClone,
        {
            let inner = self.inner()?;
            if inner.strong() == 0 {
                None
            } else {
                unsafe {
                    inner.inc_strong();
                    Some(Rc::from_inner_in(self.ptr, self.alloc.clone()))
                }
            }
        }
        pub fn strong_count(&self) -> usize {
            if let Some(inner) = self.inner() { inner.strong() } else { 0 }
        }
        pub fn weak_count(&self) -> usize {
            if let Some(inner) = self.inner() {
                if inner.strong() > 0 {
                    inner.weak() - 1 // subtract the implicit weak ptr
                } else {
                    0
                }
            } else {
                0
            }
        }
        #[inline]
        fn inner(&self) -> Option<WeakInner<'_>> {
            if is_dangling(self.ptr.as_ptr()) {
                None
            } else {
                Some(unsafe {
                    let ptr = self.ptr.as_ptr();
                    WeakInner { strong: &(*ptr).strong, weak: &(*ptr).weak }
                })
            }
        }
        #[inline]
        pub fn ptr_eq(&self, other: &Self) -> bool {
            ptr::addr_eq(self.ptr.as_ptr(), other.ptr.as_ptr())
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for Weak<T, A> {
        fn drop(&mut self) {
            let inner = if let Some(inner) = self.inner() { inner } else { return };
            inner.dec_weak();
            if inner.weak() == 0 {
                unsafe {
                    self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()));
                }
            }
        }
    }
    impl<T: ?Sized, A: AllocatorClone> Clone for Weak<T, A> {
        #[inline]
        fn clone(&self) -> Weak<T, A> {
            if let Some(inner) = self.inner() {
                inner.inc_weak()
            }
            Weak { ptr: self.ptr, alloc: self.alloc.clone() }
        }
    }
    impl<T: ?Sized, A: Allocator> fmt::Debug for Weak<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "(Weak)")
        }
    }
    impl<T> Default for Weak<T> {
        fn default() -> Weak<T> {
            Weak::new()
        }
    }
    trait RcInnerPtr {
        fn weak_ref(&self) -> &Cell<usize>;
        fn strong_ref(&self) -> &Cell<usize>;
        #[inline]
        fn strong(&self) -> usize {
            self.strong_ref().get()
        }
        #[inline]
        fn inc_strong(&self) {
            let strong = self.strong();
            unsafe {
                hint::assert_unchecked(strong != 0);
            }
            let strong = strong.wrapping_add(1);
            self.strong_ref().set(strong);
            if intrinsics::unlikely(strong == 0) {
                intrinsics::abort_immediate();
            }
        }
        #[inline]
        fn dec_strong(&self) {
            self.strong_ref().set(self.strong() - 1);
        }
        #[inline]
        fn weak(&self) -> usize {
            self.weak_ref().get()
        }
        #[inline]
        fn inc_weak(&self) {
            let weak = self.weak();
            unsafe {
                hint::assert_unchecked(weak != 0);
            }
            let weak = weak.wrapping_add(1);
            self.weak_ref().set(weak);
            if intrinsics::unlikely(weak == 0) {
                intrinsics::abort_immediate();
            }
        }
        #[inline]
        fn dec_weak(&self) {
            self.weak_ref().set(self.weak() - 1);
        }
    }
    impl<T: ?Sized> RcInnerPtr for RcInner<T> {
        #[inline(always)]
        fn weak_ref(&self) -> &Cell<usize> {
            &self.weak
        }
        #[inline(always)]
        fn strong_ref(&self) -> &Cell<usize> {
            &self.strong
        }
    }
    impl<'a> RcInnerPtr for WeakInner<'a> {
        #[inline(always)]
        fn weak_ref(&self) -> &Cell<usize> {
            self.weak
        }
        #[inline(always)]
        fn strong_ref(&self) -> &Cell<usize> {
            self.strong
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for Rc<T, A> {
        fn borrow(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsRef<T> for Rc<T, A> {
        fn as_ref(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> Unpin for Rc<T, A> {}
    unsafe fn data_offset<T: ?Sized>(ptr: *const T) -> usize {
        unsafe { data_offset_alignment(Alignment::of_val_raw(ptr)) }
    }
    #[inline]
    fn data_offset_alignment(alignment: Alignment) -> usize {
        let layout = Layout::new::<RcInner<()>>();
        layout.size() + layout.padding_needed_for(alignment)
    }
    pub struct UniqueRc<
        T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<RcInner<T>>,
        _marker: PhantomData<RcInner<T>>,
        _marker2: PhantomData<*mut T>,
        alloc: A,
    }
    impl<T: ?Sized, A: Allocator> !Send for UniqueRc<T, A> {}
    impl<T: ?Sized, A: Allocator> !Sync for UniqueRc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<UniqueRc<U, A>>
        for UniqueRc<T, A>
    {
    }
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<UniqueRc<U>> for UniqueRc<T> {}
    impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for UniqueRc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for UniqueRc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized, A: Allocator> fmt::Pointer for UniqueRc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&(&raw const **self), f)
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for UniqueRc<T, A> {
        fn borrow(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::BorrowMut<T> for UniqueRc<T, A> {
        fn borrow_mut(&mut self) -> &mut T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsRef<T> for UniqueRc<T, A> {
        fn as_ref(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsMut<T> for UniqueRc<T, A> {
        fn as_mut(&mut self) -> &mut T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> Unpin for UniqueRc<T, A> {}
    impl<T> From<T> for UniqueRc<T> {
        #[inline(always)]
        fn from(value: T) -> Self {
            Self::new(value)
        }
    }
    impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for UniqueRc<T, A> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            PartialEq::eq(&**self, &**other)
        }
        #[inline]
        fn ne(&self, other: &Self) -> bool {
            PartialEq::ne(&**self, &**other)
        }
    }
    impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for UniqueRc<T, A> {
        #[inline(always)]
        fn partial_cmp(&self, other: &UniqueRc<T, A>) -> Option<Ordering> {
            (**self).partial_cmp(&**other)
        }
        #[inline(always)]
        fn lt(&self, other: &UniqueRc<T, A>) -> bool {
            **self < **other
        }
        #[inline(always)]
        fn le(&self, other: &UniqueRc<T, A>) -> bool {
            **self <= **other
        }
        #[inline(always)]
        fn gt(&self, other: &UniqueRc<T, A>) -> bool {
            **self > **other
        }
        #[inline(always)]
        fn ge(&self, other: &UniqueRc<T, A>) -> bool {
            **self >= **other
        }
    }
    impl<T: ?Sized + Ord, A: Allocator> Ord for UniqueRc<T, A> {
        #[inline]
        fn cmp(&self, other: &UniqueRc<T, A>) -> Ordering {
            (**self).cmp(&**other)
        }
    }
    impl<T: ?Sized + Eq, A: Allocator> Eq for UniqueRc<T, A> {}
    impl<T: ?Sized + Hash, A: Allocator> Hash for UniqueRc<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }
    impl<T> UniqueRc<T> {
        pub fn new(value: T) -> Self {
            Self::new_in(value, Global)
        }
        pub fn try_new(value: T) -> Result<Self, AllocError> {
            Self::try_new_in(value, Global)
        }
    }
    impl<T, A: Allocator> UniqueRc<T, A> {
        pub fn new_in(value: T, alloc: A) -> Self {
            let (ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
                RcInner {
                    strong: Cell::new(0),
                    weak: Cell::new(1),
                    value,
                },
                alloc,
            ));
            Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
        }
        pub fn try_new_in(value: T, alloc: A) -> Result<Self, AllocError> {
            let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
                RcInner {
                    strong: Cell::new(0),
                    weak: Cell::new(1),
                    value,
                },
                alloc,
            )?);
            Ok(Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc })
        }
        pub fn unwrap_with_allocator(this: Self) -> (T, A) {
            let inner_ptr = this.ptr;
            let (data_ptr, alloc) = Self::into_raw_with_allocator(this);
            let val = unsafe { data_ptr.read() };
            drop(Weak { ptr: inner_ptr, alloc: &alloc });
            (val, alloc)
        }
        pub fn unwrap(this: Self) -> T {
            Self::unwrap_with_allocator(this).0
        }
        pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> UniqueRc<U, A> {
            if size_of::<T>() == size_of::<U>()
                && align_of::<T>() == align_of::<U>()
                && UniqueRc::weak_count(&this) == 0
            {
                unsafe {
                    let (ptr, alloc) = UniqueRc::into_raw_with_allocator(this);
                    let value = ptr.read();
                    let allocation =
                        UniqueRc::from_raw_with_allocator(ptr.cast::<mem::MaybeUninit<U>>(), alloc);
                    UniqueRc::write(allocation, f(value))
                }
            } else {
                let (val, alloc) = UniqueRc::unwrap_with_allocator(this);
                UniqueRc::new_in(f(val), alloc)
            }
        }
    }
    impl<T: ?Sized, A: Allocator> UniqueRc<T, A> {
        unsafe fn from_raw_with_allocator(ptr: *const T, alloc: A) -> Self {
            let offset = unsafe { data_offset(ptr) };
            let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };
            Self {
                ptr: unsafe { NonNull::new_unchecked(rc_ptr) },
                _marker: PhantomData,
                _marker2: PhantomData,
                alloc,
            }
        }
        fn into_raw_with_allocator(this: Self) -> (*const T, A) {
            let this = ManuallyDrop::new(this);
            (Self::as_ptr(&this), unsafe { ptr::read(&this.alloc) })
        }
        pub fn into_rc(this: Self) -> Rc<T, A> {
            let mut this = ManuallyDrop::new(this);
            let alloc: A = unsafe { ptr::read(&this.alloc) };
            unsafe {
                this.ptr.as_mut().strong.set(1);
                Rc::from_inner_in(this.ptr, alloc)
            }
        }
        fn weak_count(this: &Self) -> usize {
            this.inner().weak() - 1
        }
        fn inner(&self) -> &RcInner<T> {
            unsafe { self.ptr.as_ref() }
        }
        fn as_ptr(this: &Self) -> *const T {
            let ptr: *mut RcInner<T> = NonNull::as_ptr(this.ptr);
            unsafe { &raw mut (*ptr).value }
        }
        #[inline]
        fn into_inner_with_allocator(this: Self) -> (NonNull<RcInner<T>>, A) {
            let this = mem::ManuallyDrop::new(this);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
        #[inline]
        unsafe fn from_inner_in(ptr: NonNull<RcInner<T>>, alloc: A) -> Self {
            Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
        }
    }
    impl<T: ?Sized, A: AllocatorClone> UniqueRc<T, A> {
        pub fn downgrade(this: &Self) -> Weak<T, A> {
            unsafe {
                this.ptr.as_ref().inc_weak();
            }
            Weak { ptr: this.ptr, alloc: this.alloc.clone() }
        }
    }
    impl<T, A: Allocator> UniqueRc<mem::MaybeUninit<T>, A> {
        pub fn write(mut this: Self, value: T) -> UniqueRc<T, A> {
            unsafe {
                this.write(value);
                this.assume_init()
            }
        }
        pub unsafe fn assume_init(self) -> UniqueRc<T, A> {
            let (ptr, alloc) = UniqueRc::into_inner_with_allocator(self);
            unsafe { UniqueRc::from_inner_in(ptr.cast(), alloc) }
        }
    }
    impl<T: ?Sized, A: Allocator> Deref for UniqueRc<T, A> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &self.ptr.as_ref().value }
        }
    }
    impl<T: ?Sized, A: Allocator> DerefMut for UniqueRc<T, A> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut (*self.ptr.as_ptr()).value }
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for UniqueRc<T, A> {
        fn drop(&mut self) {
            unsafe {
                drop_in_place(DerefMut::deref_mut(self));
                self.ptr.as_ref().dec_weak();
                if self.ptr.as_ref().weak() == 0 {
                    self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()));
                }
            }
        }
    }
    struct UniqueRcUninit<T: ?Sized, A: Allocator> {
        ptr: NonNull<RcInner<T>>,
        layout_for_value: Layout,
        alloc: Option<A>,
    }
    impl<T: ?Sized, A: Allocator> UniqueRcUninit<T, A> {
        fn new(for_value: &T, alloc: A) -> UniqueRcUninit<T, A> {
            let layout = Layout::for_value(for_value);
            let ptr = unsafe {
                Rc::allocate_for_layout(
                    layout,
                    |layout_for_rc_inner| alloc.allocate(layout_for_rc_inner),
                    |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const RcInner<T>),
                )
            };
            Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) }
        }
        fn try_new(for_value: &T, alloc: A) -> Result<UniqueRcUninit<T, A>, AllocError> {
            let layout = Layout::for_value(for_value);
            let ptr = unsafe {
                Rc::try_allocate_for_layout(
                    layout,
                    |layout_for_rc_inner| alloc.allocate(layout_for_rc_inner),
                    |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const RcInner<T>),
                )?
            };
            Ok(Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) })
        }
        fn data_ptr(&mut self) -> *mut T {
            let offset = data_offset_alignment(self.layout_for_value.alignment());
            unsafe { self.ptr.as_ptr().byte_add(offset) as *mut T }
        }
        unsafe fn into_rc(self) -> Rc<T, A> {
            let mut this = ManuallyDrop::new(self);
            let ptr = this.ptr;
            let alloc = this.alloc.take().unwrap();
            unsafe { Rc::from_ptr_in(ptr.as_ptr(), alloc) }
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for UniqueRcUninit<T, A> {
        fn drop(&mut self) {
            unsafe {
                self.alloc.take().unwrap().deallocate(
                    self.ptr.cast(),
                    rc_inner_layout_for_value_layout(self.layout_for_value),
                );
            }
        }
    }
    unsafe impl<T: ?Sized + Allocator, A: Allocator> Allocator for Rc<T, A> {
        #[inline]
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            (**self).allocate(layout)
        }
        #[inline]
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            (**self).allocate_zeroed(layout)
        }
        #[inline]
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
            unsafe { (**self).deallocate(ptr, layout) }
        }
        #[inline]
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow(ptr, old_layout, new_layout) }
        }
        #[inline]
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
        }
        #[inline]
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).shrink(ptr, old_layout, new_layout) }
        }
    }
    impl<T: ?Sized + Allocator, A: Allocator> AllocatorNightly for Rc<T, A> {}
    unsafe impl<T: Allocator + ?Sized, A: AllocatorClone> AllocatorClone for Rc<T, A> {}
}
pub(crate) mod arc {
    use crate::any::Any;
    use crate::clone::TrivialClone;
    use crate::clone::CloneToUninit;
    use crate::cmp::Ordering;
    use crate::hash::{Hash, Hasher};
    use crate::iter;
    use crate::marker::{PhantomData, Unsize};
    use crate::mem::{self, Alignment, ManuallyDrop};
    use crate::num::NonZeroUsize;
    use crate::ops::{CoerceUnsized, Deref, DerefMut, DispatchFromDyn, LegacyReceiver};
    use crate::pin::{Pin, PinSafePointer};
    use crate::ptr::{self, NonNull};
    use crate::slice::from_raw_parts_mut;
    use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
    use crate::sync::atomic::{self, AtomicUsize};
    use crate::{borrow, fmt, hint, intrinsics};
    use crate::alloc::handle_alloc_error;
    use crate::alloc::{
        AllocError, Allocator, AllocatorClone, AllocatorNightly, Global, Layout, StaticAllocator,
    };
    use crate::borrow::{Cow, ToOwned};
    use crate::boxed::Box;
    use crate::rc::is_dangling;
    use crate::string::String;
    use crate::vec::Vec;
    const MAX_REFCOUNT: usize = (isize::MAX) as usize;
    #[cold]
    fn panic_arc_overflow() -> ! {
        panic!("Arc counter overflow");
    }
    #[cfg(not(sanitize = "thread"))]
    macro_rules! acquire {
        ($x:expr) => {
            atomic::fence(Acquire)
        };
    }
    #[cfg(sanitize = "thread")]
    macro_rules! acquire {
        ($x:expr) => {
            $x.load(Acquire)
        };
    }
    pub struct Arc<
    T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<ArcInner<T>>,
        phantom: PhantomData<ArcInner<T>>,
        alloc: A,
    }
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for Arc<T, A> {}
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for Arc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Arc<U, A>> for Arc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Arc<U>> for Arc<T> {}
    impl<T: ?Sized> Arc<T> {
        unsafe fn from_inner(ptr: NonNull<ArcInner<T>>) -> Self {
            unsafe { Self::from_inner_in(ptr, Global) }
        }
        unsafe fn from_ptr(ptr: *mut ArcInner<T>) -> Self {
            unsafe { Self::from_ptr_in(ptr, Global) }
        }
    }
    impl<T: ?Sized, A: Allocator> Arc<T, A> {
        #[inline]
        fn into_inner_with_allocator(this: Self) -> (NonNull<ArcInner<T>>, A) {
            let this = mem::ManuallyDrop::new(this);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
        #[inline]
        unsafe fn from_inner_in(ptr: NonNull<ArcInner<T>>, alloc: A) -> Self {
            Self { ptr, phantom: PhantomData, alloc }
        }
        #[inline]
        unsafe fn from_ptr_in(ptr: *mut ArcInner<T>, alloc: A) -> Self {
            unsafe { Self::from_inner_in(NonNull::new_unchecked(ptr), alloc) }
        }
    }
    pub struct Weak<
        T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<ArcInner<T>>,
        alloc: A,
    }
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for Weak<T, A> {}
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for Weak<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Weak<U, A>> for Weak<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Weak<U>> for Weak<T> {}
    impl<T: ?Sized, A: Allocator> fmt::Debug for Weak<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "(Weak)")
        }
    }
    #[repr(C, align(2))]
    struct ArcInner<T: ?Sized> {
        strong: AtomicUsize,
        weak: AtomicUsize,
        data: T,
    }
    fn arcinner_layout_for_value_layout(layout: Layout) -> Layout {
        Layout::new::<ArcInner<()>>()
            .extend(layout)
            .unwrap_or_else(|_| panic!("capacity overflow"))
            .0
            .pad_to_align()
    }
    unsafe impl<T: ?Sized + Sync + Send> Send for ArcInner<T> {}
    unsafe impl<T: ?Sized + Sync + Send> Sync for ArcInner<T> {}
    impl<T> Arc<T> {
        #[inline]
        pub fn new(data: T) -> Arc<T> {
            let x: Box<_> = Box::new(ArcInner {
                strong: atomic::AtomicUsize::new(1),
                weak: atomic::AtomicUsize::new(1),
                data,
            });
            unsafe { Self::from_inner(Box::into_non_null(x)) }
        }
        #[inline]
        pub fn new_cyclic<F>(data_fn: F) -> Arc<T>
        where
            F: FnOnce(&Weak<T>) -> T,
        {
            Self::new_cyclic_in(data_fn, Global)
        }
        #[inline]
        pub fn new_uninit() -> Arc<mem::MaybeUninit<T>> {
            unsafe {
                Arc::from_ptr(Arc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate(layout),
                    <*mut u8>::cast,
                ))
            }
        }
        #[inline]
        pub fn new_zeroed() -> Arc<mem::MaybeUninit<T>> {
            unsafe {
                Arc::from_ptr(Arc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate_zeroed(layout),
                    <*mut u8>::cast,
                ))
            }
        }
        pub fn pin(data: T) -> Pin<Arc<T>> {
            unsafe { Pin::new_unchecked(Arc::new(data)) }
        }
        #[inline]
        pub fn try_pin(data: T) -> Result<Pin<Arc<T>>, AllocError> {
            unsafe { Ok(Pin::new_unchecked(Arc::try_new(data)?)) }
        }
        #[inline]
        pub fn try_new(data: T) -> Result<Arc<T>, AllocError> {
            let x: Box<_> = Box::try_new(ArcInner {
                strong: atomic::AtomicUsize::new(1),
                weak: atomic::AtomicUsize::new(1),
                data,
            })?;
            unsafe { Ok(Self::from_inner(Box::into_non_null(x))) }
        }
        pub fn try_new_uninit() -> Result<Arc<mem::MaybeUninit<T>>, AllocError> {
            unsafe {
                Ok(Arc::from_ptr(Arc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate(layout),
                    <*mut u8>::cast,
                )?))
            }
        }
        pub fn try_new_zeroed() -> Result<Arc<mem::MaybeUninit<T>>, AllocError> {
            unsafe {
                Ok(Arc::from_ptr(Arc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| Global.allocate_zeroed(layout),
                    <*mut u8>::cast,
                )?))
            }
        }
    }
    impl<T, A: Allocator> Arc<T, A> {
        #[inline]
        pub fn new_in(data: T, alloc: A) -> Arc<T, A> {
            let x = Box::new_in(
                ArcInner {
                    strong: atomic::AtomicUsize::new(1),
                    weak: atomic::AtomicUsize::new(1),
                    data,
                },
                alloc,
            );
            let (ptr, alloc) = Box::into_non_null_with_allocator(x);
            unsafe { Self::from_inner_in(ptr, alloc) }
        }
        #[inline]
        pub fn new_uninit_in(alloc: A) -> Arc<mem::MaybeUninit<T>, A> {
            unsafe {
                Arc::from_ptr_in(
                    Arc::allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate(layout),
                        <*mut u8>::cast,
                    ),
                    alloc,
                )
            }
        }
        #[inline]
        pub fn new_zeroed_in(alloc: A) -> Arc<mem::MaybeUninit<T>, A> {
            unsafe {
                Arc::from_ptr_in(
                    Arc::allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate_zeroed(layout),
                        <*mut u8>::cast,
                    ),
                    alloc,
                )
            }
        }
        #[inline]
        pub fn new_cyclic_in<F>(data_fn: F, alloc: A) -> Arc<T, A>
        where
            F: FnOnce(&Weak<T, A>) -> T,
        {
            let (uninit_ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
                ArcInner {
                    strong: atomic::AtomicUsize::new(0),
                    weak: atomic::AtomicUsize::new(1),
                    data: mem::MaybeUninit::<T>::uninit(),
                },
                alloc,
            ));
            let init_ptr: NonNull<ArcInner<T>> = uninit_ptr.cast();
            let weak = Weak { ptr: init_ptr, alloc };
            let data = data_fn(&weak);
            let inner = init_ptr.as_ptr();
            unsafe {
                ptr::write(&raw mut (*inner).data, data);
                let prev_value = (*inner).strong.fetch_add(1, Release);
                debug_assert_eq!(prev_value, 0, "No prior strong references should exist");
                let alloc = weak.into_raw_with_allocator().1;
                Arc::from_inner_in(init_ptr, alloc)
            }
        }
        #[inline]
        pub fn pin_in(data: T, alloc: A) -> Pin<Arc<T, A>>
        where
            A: StaticAllocator,
        {
            unsafe { Pin::new_unchecked(Arc::new_in(data, alloc)) }
        }
        #[inline]
        pub fn try_pin_in(data: T, alloc: A) -> Result<Pin<Arc<T, A>>, AllocError>
        where
            A: StaticAllocator,
        {
            unsafe { Ok(Pin::new_unchecked(Arc::try_new_in(data, alloc)?)) }
        }
        #[inline]
        pub fn try_new_in(data: T, alloc: A) -> Result<Arc<T, A>, AllocError> {
            let x = Box::try_new_in(
                ArcInner {
                    strong: atomic::AtomicUsize::new(1),
                    weak: atomic::AtomicUsize::new(1),
                    data,
                },
                alloc,
            )?;
            let (ptr, alloc) = Box::into_non_null_with_allocator(x);
            Ok(unsafe { Self::from_inner_in(ptr, alloc) })
        }
        #[inline]
        pub fn try_new_uninit_in(alloc: A) -> Result<Arc<mem::MaybeUninit<T>, A>, AllocError> {
            unsafe {
                Ok(Arc::from_ptr_in(
                    Arc::try_allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate(layout),
                        <*mut u8>::cast,
                    )?,
                    alloc,
                ))
            }
        }
        #[inline]
        pub fn try_new_zeroed_in(alloc: A) -> Result<Arc<mem::MaybeUninit<T>, A>, AllocError> {
            unsafe {
                Ok(Arc::from_ptr_in(
                    Arc::try_allocate_for_layout(
                        Layout::new::<T>(),
                        |layout| alloc.allocate_zeroed(layout),
                        <*mut u8>::cast,
                    )?,
                    alloc,
                ))
            }
        }
        #[inline]
        pub fn try_unwrap(this: Self) -> Result<T, Self> {
            if this.inner().strong.compare_exchange(1, 0, Relaxed, Relaxed).is_err() {
                return Err(this);
            }
            acquire!(this.inner().strong);
            let this = ManuallyDrop::new(this);
            let elem: T = unsafe { ptr::read(&this.ptr.as_ref().data) };
            let alloc: A = unsafe { ptr::read(&this.alloc) };
            let _weak = Weak { ptr: this.ptr, alloc };
            Ok(elem)
        }
        #[inline]
        pub fn into_inner(this: Self) -> Option<T> {
            let mut this = mem::ManuallyDrop::new(this);
            if this.inner().strong.fetch_sub(1, Release) != 1 {
                unsafe { ptr::drop_in_place(&mut this.alloc) };
                return None;
            }
            acquire!(this.inner().strong);
            let inner = unsafe { ptr::read(Self::get_mut_unchecked(&mut this)) };
            let alloc = unsafe { ptr::read(&this.alloc) };
            drop(Weak { ptr: this.ptr, alloc });
            Some(inner)
        }
        pub fn map<U>(this: Self, f: impl FnOnce(&T) -> U) -> Arc<U, A> {
            if size_of::<T>() == size_of::<U>()
                && align_of::<T>() == align_of::<U>()
                && Arc::is_unique(&this)
            {
                unsafe {
                    let (ptr, alloc) = Arc::into_raw_with_allocator(this);
                    let value = ptr.read();
                    let mut allocation = Arc::from_raw_in(ptr.cast::<mem::MaybeUninit<U>>(), alloc);
                    Arc::get_mut_unchecked(&mut allocation).write(f(&value));
                    allocation.assume_init()
                }
            } else {
                let output = f(&*this);
                let (ptr, alloc) = Arc::into_raw_with_allocator(this);
                unsafe { Arc::decrement_strong_count_in(ptr, &alloc) }
                Arc::new_in(output, alloc)
            }
        }
    }
    impl<T> Arc<[T]> {
        #[inline]
        pub fn new_uninit_slice(len: usize) -> Arc<[mem::MaybeUninit<T>]> {
            unsafe { Arc::from_ptr(Arc::allocate_for_slice(len)) }
        }
        #[inline]
        pub fn new_zeroed_slice(len: usize) -> Arc<[mem::MaybeUninit<T>]> {
            unsafe {
                Arc::from_ptr(Arc::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| Global.allocate_zeroed(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[mem::MaybeUninit<T>]>,
                ))
            }
        }
    }
    impl<T, A: Allocator> Arc<[T], A> {
        #[inline]
        pub fn new_uninit_slice_in(len: usize, alloc: A) -> Arc<[mem::MaybeUninit<T>], A> {
            unsafe { Arc::from_ptr_in(Arc::allocate_for_slice_in(len, &alloc), alloc) }
        }
        #[inline]
        pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Arc<[mem::MaybeUninit<T>], A> {
            unsafe {
                Arc::from_ptr_in(
                    Arc::allocate_for_layout(
                        Layout::array::<T>(len).unwrap(),
                        |layout| alloc.allocate_zeroed(layout),
                        |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[mem::MaybeUninit<T>]>,
                    ),
                    alloc,
                )
            }
        }
        #[inline]
        pub fn into_array<const N: usize>(self) -> Result<Arc<[T; N], A>, Self> {
            if self.len() == N {
                let (ptr, alloc) = Self::into_raw_with_allocator(self);
                let ptr = ptr as *const [T; N];
                let me = unsafe { Arc::from_raw_in(ptr, alloc) };
                Ok(me)
            } else {
                Err(self)
            }
        }
    }
    impl<T, A: Allocator> Arc<mem::MaybeUninit<T>, A> {
        #[inline]
        pub unsafe fn assume_init(self) -> Arc<T, A> {
            let (ptr, alloc) = Arc::into_inner_with_allocator(self);
            unsafe { Arc::from_inner_in(ptr.cast(), alloc) }
        }
    }
    impl<T: ?Sized + CloneToUninit> Arc<T> {
        pub fn clone_from_ref(value: &T) -> Arc<T> {
            Arc::clone_from_ref_in(value, Global)
        }
        pub fn try_clone_from_ref(value: &T) -> Result<Arc<T>, AllocError> {
            Arc::try_clone_from_ref_in(value, Global)
        }
    }
    impl<T: ?Sized + CloneToUninit, A: Allocator> Arc<T, A> {
        pub fn clone_from_ref_in(value: &T, alloc: A) -> Arc<T, A> {
            let mut in_progress: UniqueArcUninit<T, A> = UniqueArcUninit::new(value, alloc);
            unsafe {
                value.clone_to_uninit(in_progress.data_ptr().cast());
                in_progress.into_arc()
            }
        }
        pub fn try_clone_from_ref_in(value: &T, alloc: A) -> Result<Arc<T, A>, AllocError> {
            let mut in_progress: UniqueArcUninit<T, A> = UniqueArcUninit::try_new(value, alloc)?;
            let initialized_clone = unsafe {
                value.clone_to_uninit(in_progress.data_ptr().cast());
                in_progress.into_arc()
            };
            Ok(initialized_clone)
        }
    }
    impl<T, A: Allocator> Arc<[mem::MaybeUninit<T>], A> {
        #[inline]
        pub unsafe fn assume_init(self) -> Arc<[T], A> {
            let (ptr, alloc) = Arc::into_inner_with_allocator(self);
            unsafe { Arc::from_ptr_in(ptr.as_ptr() as _, alloc) }
        }
    }
    impl<T: ?Sized> Arc<T> {
        #[inline]
        pub unsafe fn from_raw(ptr: *const T) -> Self {
            unsafe { Arc::from_raw_in(ptr, Global) }
        }
        #[lint::never_returns_null_ptr]
        pub fn into_raw(this: Self) -> *const T {
            let this = ManuallyDrop::new(this);
            Self::as_ptr(&*this)
        }
        #[inline]
        pub unsafe fn increment_strong_count(ptr: *const T) {
            unsafe { Arc::increment_strong_count_in(ptr, Global) }
        }
        #[inline]
        pub unsafe fn decrement_strong_count(ptr: *const T) {
            unsafe { Arc::decrement_strong_count_in(ptr, Global) }
        }
        #[inline]
        pub unsafe fn strong_count_from_raw(ptr: *const T) -> usize {
            let offset = unsafe { data_offset(ptr) };
            let arc_ptr = unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> };
            unsafe { (*arc_ptr).strong.load(Relaxed) }
        }
    }
    impl<T: ?Sized, A: Allocator> Arc<T, A> {
        #[inline]
        pub fn allocator(this: &Self) -> &A {
            &this.alloc
        }
        pub fn into_raw_with_allocator(this: Self) -> (*const T, A) {
            let this = mem::ManuallyDrop::new(this);
            let ptr = Self::as_ptr(&this);
            let alloc = unsafe { ptr::read(&this.alloc) };
            (ptr, alloc)
        }
        #[lint::never_returns_null_ptr]
        pub fn as_ptr(this: &Self) -> *const T {
            let ptr: *mut ArcInner<T> = NonNull::as_ptr(this.ptr);
            unsafe { &raw mut (*ptr).data }
        }
        #[inline]
        pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
            unsafe {
                let offset = data_offset(ptr);
                let arc_ptr = ptr.byte_sub(offset) as *mut ArcInner<T>;
                Self::from_ptr_in(arc_ptr, alloc)
            }
        }
        pub fn downgrade(this: &Self) -> Weak<T, A>
        where
            A: AllocatorClone,
        {
            let mut cur = this.inner().weak.load(Relaxed);
            loop {
                if cur == usize::MAX {
                    hint::spin_loop();
                    cur = this.inner().weak.load(Relaxed);
                    continue;
                }
                if cur > MAX_REFCOUNT {
                    panic_arc_overflow();
                }
                match this.inner().weak.compare_exchange_weak(cur, cur + 1, Acquire, Relaxed) {
                    Ok(_) => {
                        debug_assert!(!is_dangling(this.ptr.as_ptr()));
                        return Weak { ptr: this.ptr, alloc: this.alloc.clone() };
                    }
                    Err(old) => cur = old,
                }
            }
        }
        #[inline]
        pub fn weak_count(this: &Self) -> usize {
            let cnt = this.inner().weak.load(Relaxed);
            if cnt == usize::MAX { 0 } else { cnt - 1 }
        }
        #[inline]
        pub fn strong_count(this: &Self) -> usize {
            this.inner().strong.load(Relaxed)
        }
        #[inline]
        pub unsafe fn increment_strong_count_in(ptr: *const T, alloc: A)
        where
            A: AllocatorClone,
        {
            let arc = unsafe { mem::ManuallyDrop::new(Arc::from_raw_in(ptr, alloc)) };
            let _arc_clone: mem::ManuallyDrop<_> = arc.clone();
        }
        #[inline]
        pub unsafe fn decrement_strong_count_in(ptr: *const T, alloc: A) {
            unsafe { drop(Arc::from_raw_in(ptr, alloc)) };
        }
        #[inline]
        fn inner(&self) -> &ArcInner<T> {
            unsafe { self.ptr.as_ref() }
        }
        #[inline(never)]
        unsafe fn drop_slow(&mut self) {
            let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };
            unsafe { ptr::drop_in_place(&mut (*self.ptr.as_ptr()).data) };
        }
        #[inline]
        pub fn ptr_eq(this: &Self, other: &Self) -> bool {
            ptr::addr_eq(this.ptr.as_ptr(), other.ptr.as_ptr())
        }
    }
    impl<T: ?Sized> Arc<T> {
        unsafe fn allocate_for_layout(
            value_layout: Layout,
            allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
            mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
        ) -> *mut ArcInner<T> {
            let layout = arcinner_layout_for_value_layout(value_layout);
            let ptr = allocate(layout).unwrap_or_else(|_| handle_alloc_error(layout));
            unsafe { Self::initialize_arcinner(ptr, layout, mem_to_arcinner) }
        }
        unsafe fn try_allocate_for_layout(
            value_layout: Layout,
            allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
            mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
        ) -> Result<*mut ArcInner<T>, AllocError> {
            let layout = arcinner_layout_for_value_layout(value_layout);
            let ptr = allocate(layout)?;
            let inner = unsafe { Self::initialize_arcinner(ptr, layout, mem_to_arcinner) };
            Ok(inner)
        }
        unsafe fn initialize_arcinner(
            ptr: NonNull<[u8]>,
            layout: Layout,
            mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
        ) -> *mut ArcInner<T> {
            let inner = mem_to_arcinner(ptr.as_non_null_ptr().as_ptr());
            debug_assert_eq!(unsafe { Layout::for_value_raw(inner) }, layout);
            unsafe {
                (&raw mut (*inner).strong).write(atomic::AtomicUsize::new(1));
                (&raw mut (*inner).weak).write(atomic::AtomicUsize::new(1));
            }
            inner
        }
    }
    impl<T: ?Sized, A: Allocator> Arc<T, A> {
        #[inline]
        unsafe fn allocate_for_ptr_in(ptr: *const T, alloc: &A) -> *mut ArcInner<T> {
            unsafe {
                Arc::allocate_for_layout(
                    Layout::for_value_raw(ptr),
                    |layout| alloc.allocate(layout),
                    |mem| mem.with_metadata_of(ptr as *const ArcInner<T>),
                )
            }
        }
        fn from_box_in(src: Box<T, A>) -> Arc<T, A> {
            unsafe {
                let value_size = size_of_val(&*src);
                let ptr = Self::allocate_for_ptr_in(&*src, Box::allocator(&src));
                ptr::copy_nonoverlapping(
                    (&raw const *src) as *const u8,
                    (&raw mut (*ptr).data) as *mut u8,
                    value_size,
                );
                let (bptr, alloc) = Box::into_raw_with_allocator(src);
                let src = Box::from_raw_in(bptr as *mut mem::ManuallyDrop<T>, &alloc);
                drop(src);
                Self::from_ptr_in(ptr, alloc)
            }
        }
    }
    impl<T> Arc<[T]> {
        unsafe fn allocate_for_slice(len: usize) -> *mut ArcInner<[T]> {
            unsafe {
                Self::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| Global.allocate(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[T]>,
                )
            }
        }
        unsafe fn copy_from_slice(v: &[T]) -> Arc<[T]> {
            unsafe {
                let ptr = Self::allocate_for_slice(v.len());
                ptr::copy_nonoverlapping(v.as_ptr(), (&raw mut (*ptr).data) as *mut T, v.len());
                Self::from_ptr(ptr)
            }
        }
        unsafe fn from_iter_exact(iter: impl Iterator<Item = T>, len: usize) -> Arc<[T]> {
            struct Guard<T> {
                mem: NonNull<u8>,
                elems: *mut T,
                layout: Layout,
                n_elems: usize,
            }
            impl<T> Drop for Guard<T> {
                fn drop(&mut self) {
                    unsafe {
                        let slice = from_raw_parts_mut(self.elems, self.n_elems);
                        ptr::drop_in_place(slice);
                        Global.deallocate(self.mem, self.layout);
                    }
                }
            }
            unsafe {
                let ptr = Self::allocate_for_slice(len);
                let mem = ptr as *mut _ as *mut u8;
                let layout = Layout::for_value_raw(ptr);
                let elems = (&raw mut (*ptr).data) as *mut T;
                let mut guard = Guard { mem: NonNull::new_unchecked(mem), elems, layout, n_elems: 0 };
                for (i, item) in iter.enumerate() {
                    ptr::write(elems.add(i), item);
                    guard.n_elems += 1;
                }
                mem::forget(guard);
                Self::from_ptr(ptr)
            }
        }
    }
    impl<T, A: Allocator> Arc<[T], A> {
        #[inline]
        unsafe fn allocate_for_slice_in(len: usize, alloc: &A) -> *mut ArcInner<[T]> {
            unsafe {
                Arc::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| alloc.allocate(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[T]>,
                )
            }
        }
    }
    trait ArcFromSlice<T> {
        fn from_slice(slice: &[T]) -> Self;
    }
    impl<T: Clone> ArcFromSlice<T> for Arc<[T]> {
        #[inline]
        default fn from_slice(v: &[T]) -> Self {
            unsafe { Self::from_iter_exact(v.iter().cloned(), v.len()) }
        }
    }
    impl<T: TrivialClone> ArcFromSlice<T> for Arc<[T]> {
        #[inline]
        fn from_slice(v: &[T]) -> Self {
            unsafe { Arc::copy_from_slice(v) }
        }
    }
    impl<T: ?Sized, A: AllocatorClone> Clone for Arc<T, A> {
        #[inline]
        fn clone(&self) -> Arc<T, A> {
            let old_size = self.inner().strong.fetch_add(1, Relaxed);
            if old_size > MAX_REFCOUNT {
                intrinsics::abort_immediate();
            }
            unsafe { Self::from_inner_in(self.ptr, self.alloc.clone()) }
        }
    }
    impl<T: ?Sized, A: Allocator> Deref for Arc<T, A> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            &self.inner().data
        }
    }
    unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for Arc<T, A> {}
    impl<T: ?Sized> LegacyReceiver for Arc<T> {}
    impl<T: ?Sized + CloneToUninit, A: AllocatorClone> Arc<T, A> {
        #[inline]
        pub fn make_mut(this: &mut Self) -> &mut T {
            let size_of_val = size_of_val::<T>(&**this);
            if this.inner().strong.compare_exchange(1, 0, Acquire, Relaxed).is_err() {
                *this = Arc::clone_from_ref_in(&**this, this.alloc.clone());
            } else if this.inner().weak.load(Relaxed) != 1 {
                struct Guard<'a, T: ?Sized> {
                    inner: &'a ArcInner<T>,
                }
                impl<'a, T: ?Sized> Drop for Guard<'a, T> {
                    fn drop(&mut self) {
                        self.inner.strong.store(1, Release);
                    }
                }
                let guard = Guard { inner: this.inner() };
                let mut in_progress: UniqueArcUninit<T, A> =
                    UniqueArcUninit::new(&**this, this.alloc.clone());
                unsafe {
                    ptr::copy_nonoverlapping(
                        ptr::from_ref(&**this).cast::<u8>(),
                        in_progress.data_ptr().cast::<u8>(),
                        size_of_val,
                    );
                    mem::forget(guard);
                    let _weak = Weak { ptr: this.ptr, alloc: ptr::read(&this.alloc) };
                    ptr::write(this, in_progress.into_arc());
                }
            } else {
                this.inner().strong.store(1, Release);
            }
            unsafe { Self::get_mut_unchecked(this) }
        }
    }
    impl<T: Clone, A: Allocator> Arc<T, A> {
        #[inline]
        pub fn unwrap_or_clone(this: Self) -> T {
            Arc::try_unwrap(this).unwrap_or_else(|arc| (*arc).clone())
        }
    }
    impl<T: ?Sized, A: Allocator> Arc<T, A> {
        #[inline]
        pub fn get_mut(this: &mut Self) -> Option<&mut T> {
            if Self::is_unique(this) {
                unsafe { Some(Arc::get_mut_unchecked(this)) }
            } else {
                None
            }
        }
        #[inline]
        pub unsafe fn get_mut_unchecked(this: &mut Self) -> &mut T {
            unsafe { &mut (*this.ptr.as_ptr()).data }
        }
        #[inline]
        pub fn is_unique(this: &Self) -> bool {
            if this.inner().weak.compare_exchange(1, usize::MAX, Acquire, Relaxed).is_ok() {
                let unique = this.inner().strong.load(Acquire) == 1;
                this.inner().weak.store(1, Release);
                unique
            } else {
                false
            }
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for Arc<T, A> {
        #[inline]
        fn drop(&mut self) {
            if self.inner().strong.fetch_sub(1, Release) != 1 {
                return;
            }
            acquire!(self.inner().strong);
            debug_assert!(
                !ptr::addr_eq(self.ptr.as_ptr(), &STATIC_INNER_SLICE.inner),
                "Arcs backed by a static should never reach a strong count of 0. \
                Likely decrement_strong_count or from_raw were called too many times.",
            );
            unsafe {
                self.drop_slow();
            }
        }
    }
    impl<A: Allocator> Arc<dyn Any + Send + Sync, A> {
        #[inline]
        pub fn downcast<T>(self) -> Result<Arc<T, A>, Self>
        where
            T: Any,
        {
            if (*self).is::<T>() {
                unsafe {
                    let (ptr, alloc) = Arc::into_inner_with_allocator(self);
                    Ok(Arc::from_inner_in(ptr.cast(), alloc))
                }
            } else {
                Err(self)
            }
        }
        #[inline]
        pub unsafe fn downcast_unchecked<T>(self) -> Arc<T, A>
        where
            T: Any,
        {
            unsafe {
                let (ptr, alloc) = Arc::into_inner_with_allocator(self);
                Arc::from_inner_in(ptr.cast(), alloc)
            }
        }
    }
    impl<T> Weak<T> {
        #[inline]
        pub const fn new() -> Weak<T> {
            Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc: Global }
        }
    }
    impl<T, A: Allocator> Weak<T, A> {
        #[inline]
        pub fn new_in(alloc: A) -> Weak<T, A> {
            Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc }
        }
    }
    struct WeakInner<'a> {
        weak: &'a AtomicUsize,
        strong: &'a AtomicUsize,
    }
    impl<T: ?Sized> Weak<T> {
        #[inline]
        pub unsafe fn from_raw(ptr: *const T) -> Self {
            unsafe { Weak::from_raw_in(ptr, Global) }
        }
        pub fn into_raw(self) -> *const T {
            ManuallyDrop::new(self).as_ptr()
        }
    }
    impl<T: ?Sized, A: Allocator> Weak<T, A> {
        #[inline]
        pub fn allocator(&self) -> &A {
            &self.alloc
        }
        pub fn as_ptr(&self) -> *const T {
            let ptr: *mut ArcInner<T> = NonNull::as_ptr(self.ptr);
            if is_dangling(ptr) {
                ptr as *const T
            } else {
                unsafe { &raw mut (*ptr).data }
            }
        }
        pub fn into_raw_with_allocator(self) -> (*const T, A) {
            let this = mem::ManuallyDrop::new(self);
            let result = this.as_ptr();
            let alloc = unsafe { ptr::read(&this.alloc) };
            (result, alloc)
        }
        #[inline]
        pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
            let ptr = if is_dangling(ptr) {
                ptr as *mut ArcInner<T>
            } else {
                let offset = unsafe { data_offset(ptr) };
                unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> }
            };
            Weak { ptr: unsafe { NonNull::new_unchecked(ptr) }, alloc }
        }
    }
    impl<T: ?Sized, A: Allocator> Weak<T, A> {
        pub fn upgrade(&self) -> Option<Arc<T, A>>
        where
            A: AllocatorClone,
        {
            #[inline]
            fn checked_increment(n: usize) -> Option<usize> {
                if n == 0 {
                    return None;
                }
                if n > MAX_REFCOUNT {
                    panic_arc_overflow();
                }
                Some(n + 1)
            }
            if self.inner()?.strong.try_update(Acquire, Relaxed, checked_increment).is_ok() {
                unsafe { Some(Arc::from_inner_in(self.ptr, self.alloc.clone())) }
            } else {
                None
            }
        }
        pub fn strong_count(&self) -> usize {
            if let Some(inner) = self.inner() { inner.strong.load(Relaxed) } else { 0 }
        }
        pub fn weak_count(&self) -> usize {
            if let Some(inner) = self.inner() {
                let weak = inner.weak.load(Acquire);
                let strong = inner.strong.load(Relaxed);
                if strong == 0 {
                    0
                } else {
                    weak - 1
                }
            } else {
                0
            }
        }
        #[inline]
        fn inner(&self) -> Option<WeakInner<'_>> {
            let ptr = self.ptr.as_ptr();
            if is_dangling(ptr) {
                None
            } else {
                Some(unsafe { WeakInner { strong: &(*ptr).strong, weak: &(*ptr).weak } })
            }
        }
        #[inline]
        pub fn ptr_eq(&self, other: &Self) -> bool {
            ptr::addr_eq(self.ptr.as_ptr(), other.ptr.as_ptr())
        }
    }
    impl<T: ?Sized, A: AllocatorClone> Clone for Weak<T, A> {
        #[inline]
        fn clone(&self) -> Weak<T, A> {
            if let Some(inner) = self.inner() {
                let old_size = inner.weak.fetch_add(1, Relaxed);
                if old_size > MAX_REFCOUNT {
                    intrinsics::abort_immediate();
                }
            }
            Weak { ptr: self.ptr, alloc: self.alloc.clone() }
        }
    }
    impl<T> Default for Weak<T> {
        fn default() -> Weak<T> {
            Weak::new()
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for Weak<T, A> {
        fn drop(&mut self) {
            let inner = if let Some(inner) = self.inner() { inner } else { return };
            if inner.weak.fetch_sub(1, Release) == 1 {
                acquire!(inner.weak);
                debug_assert!(
                    !ptr::addr_eq(self.ptr.as_ptr(), &STATIC_INNER_SLICE.inner),
                    "Arc/Weaks backed by a static should never be deallocated. \
                    Likely decrement_strong_count or from_raw were called too many times.",
                );
                unsafe {
                    self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()))
                }
            }
        }
    }
    trait ArcEqIdent<T: ?Sized + PartialEq, A: Allocator> {
        fn eq(&self, other: &Arc<T, A>) -> bool;
        fn ne(&self, other: &Arc<T, A>) -> bool;
    }
    impl<T: ?Sized + PartialEq, A: Allocator> ArcEqIdent<T, A> for Arc<T, A> {
        #[inline]
        default fn eq(&self, other: &Arc<T, A>) -> bool {
            **self == **other
        }
        #[inline]
        default fn ne(&self, other: &Arc<T, A>) -> bool {
            **self != **other
        }
    }
    impl<T: ?Sized + crate::rc::MarkerEq, A: Allocator> ArcEqIdent<T, A> for Arc<T, A> {
        #[inline]
        fn eq(&self, other: &Arc<T, A>) -> bool {
            ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) || **self == **other
        }
        #[inline]
        fn ne(&self, other: &Arc<T, A>) -> bool {
            !ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) && **self != **other
        }
    }
    impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Arc<T, A> {
        #[inline]
        fn eq(&self, other: &Arc<T, A>) -> bool {
            ArcEqIdent::eq(self, other)
        }
        #[inline]
        fn ne(&self, other: &Arc<T, A>) -> bool {
            ArcEqIdent::ne(self, other)
        }
    }
    impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Arc<T, A> {
        fn partial_cmp(&self, other: &Arc<T, A>) -> Option<Ordering> {
            (**self).partial_cmp(&**other)
        }
        fn lt(&self, other: &Arc<T, A>) -> bool {
            *(*self) < *(*other)
        }
        fn le(&self, other: &Arc<T, A>) -> bool {
            *(*self) <= *(*other)
        }
        fn gt(&self, other: &Arc<T, A>) -> bool {
            *(*self) > *(*other)
        }
        fn ge(&self, other: &Arc<T, A>) -> bool {
            *(*self) >= *(*other)
        }
    }
    impl<T: ?Sized + Ord, A: Allocator> Ord for Arc<T, A> {
        fn cmp(&self, other: &Arc<T, A>) -> Ordering {
            (**self).cmp(&**other)
        }
    }
    impl<T: ?Sized + Eq, A: Allocator> Eq for Arc<T, A> {}
    impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for Arc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for Arc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized, A: Allocator> fmt::Pointer for Arc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&(&raw const **self), f)
        }
    }
    impl<T: Default> Default for Arc<T> {
        fn default() -> Arc<T> {
            unsafe {
                Self::from_inner(Box::into_non_null(Box::write(
                    Box::new_uninit(),
                    ArcInner {
                        strong: atomic::AtomicUsize::new(1),
                        weak: atomic::AtomicUsize::new(1),
                        data: T::default(),
                    },
                )))
            }
        }
    }
    #[repr(C, align(16))]
    struct SliceArcInnerForStatic {
        inner: ArcInner<[u8; 1]>,
    }
    const MAX_STATIC_INNER_SLICE_ALIGNMENT: usize = 16;
    static STATIC_INNER_SLICE: SliceArcInnerForStatic = SliceArcInnerForStatic {
        inner: ArcInner {
            strong: atomic::AtomicUsize::new(1),
            weak: atomic::AtomicUsize::new(1),
            data: [0],
        },
    };
    impl Default for Arc<str> {
        #[inline]
        fn default() -> Self {
            let arc: Arc<[u8]> = Default::default();
            debug_assert!(crate::str::from_utf8(&arc).is_ok());
            let (ptr, alloc) = Arc::into_inner_with_allocator(arc);
            unsafe { Arc::from_ptr_in(ptr.as_ptr() as *mut ArcInner<str>, alloc) }
        }
    }
    impl Default for Arc<crate::ffi::CStr> {
        #[inline]
        fn default() -> Self {
            use crate::ffi::CStr;
            let inner: NonNull<ArcInner<[u8]>> = NonNull::from(&STATIC_INNER_SLICE.inner);
            let inner: NonNull<ArcInner<CStr>> =
                NonNull::new(inner.as_ptr() as *mut ArcInner<CStr>).unwrap();
            let this: mem::ManuallyDrop<Arc<CStr>> =
                unsafe { mem::ManuallyDrop::new(Arc::from_inner(inner)) };
            (*this).clone()
        }
    }
    impl<T> Default for Arc<[T]> {
        #[inline]
        fn default() -> Self {
            if align_of::<T>() <= MAX_STATIC_INNER_SLICE_ALIGNMENT {
                let inner: NonNull<SliceArcInnerForStatic> = NonNull::from(&STATIC_INNER_SLICE);
                let inner: NonNull<ArcInner<[T; 0]>> = inner.cast();
                let this: mem::ManuallyDrop<Arc<[T; 0]>> =
                    unsafe { mem::ManuallyDrop::new(Arc::from_inner(inner)) };
                return (*this).clone();
            }
            let arr: [T; 0] = [];
            Arc::from(arr)
        }
    }
    impl<T> Default for Pin<Arc<T>>
    where
        T: ?Sized,
        Arc<T>: Default,
    {
        #[inline]
        fn default() -> Self {
            unsafe { Pin::new_unchecked(Arc::<T>::default()) }
        }
    }
    impl<T: ?Sized + Hash, A: Allocator> Hash for Arc<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state)
        }
    }
    impl<T> From<T> for Arc<T> {
        fn from(t: T) -> Self {
            Arc::new(t)
        }
    }
    impl<T, const N: usize> From<[T; N]> for Arc<[T]> {
        #[inline]
        fn from(v: [T; N]) -> Arc<[T]> {
            Arc::<[T; N]>::from(v)
        }
    }
    impl<T: Clone> From<&[T]> for Arc<[T]> {
        #[inline]
        fn from(v: &[T]) -> Arc<[T]> {
            <Self as ArcFromSlice<T>>::from_slice(v)
        }
    }
    impl<T: Clone> From<&mut [T]> for Arc<[T]> {
        #[inline]
        fn from(v: &mut [T]) -> Arc<[T]> {
            Arc::from(&*v)
        }
    }
    impl From<&str> for Arc<str> {
        #[inline]
        fn from(v: &str) -> Arc<str> {
            let arc = Arc::<[u8]>::from(v.as_bytes());
            unsafe { Arc::from_raw(Arc::into_raw(arc) as *const str) }
        }
    }
    impl From<&mut str> for Arc<str> {
        #[inline]
        fn from(v: &mut str) -> Arc<str> {
            Arc::from(&*v)
        }
    }
    impl From<String> for Arc<str> {
        #[inline]
        fn from(v: String) -> Arc<str> {
            Arc::from(&v[..])
        }
    }
    impl<T: ?Sized, A: AllocatorNightly> From<Box<T, A>> for Arc<T, A> {
        #[inline]
        fn from(v: Box<T, A>) -> Arc<T, A> {
            Arc::from_box_in(v)
        }
    }
    impl<T, A: AllocatorNightly> From<Vec<T, A>> for Arc<[T], A> {
        #[inline]
        fn from(v: Vec<T, A>) -> Arc<[T], A> {
            unsafe {
                let (vec_ptr, len, cap, alloc) = v.into_raw_parts_with_allocator();
                let rc_ptr = Self::allocate_for_slice_in(len, &alloc);
                ptr::copy_nonoverlapping(vec_ptr, (&raw mut (*rc_ptr).data) as *mut T, len);
                let _ = Vec::from_raw_parts_in(vec_ptr, 0, cap, &alloc);
                Self::from_ptr_in(rc_ptr, alloc)
            }
        }
    }
    impl<'a, B> From<Cow<'a, B>> for Arc<B>
    where
        B: ToOwned + ?Sized,
        Arc<B>: From<&'a B> + From<B::Owned>,
    {
        #[inline]
        fn from(cow: Cow<'a, B>) -> Arc<B> {
            match cow {
                Cow::Borrowed(s) => Arc::from(s),
                Cow::Owned(s) => Arc::from(s),
            }
        }
    }
    impl From<Arc<str>> for Arc<[u8]> {
        #[inline]
        fn from(rc: Arc<str>) -> Self {
            unsafe { Arc::from_raw(Arc::into_raw(rc) as *const [u8]) }
        }
    }
    impl<T, A: Allocator, const N: usize> TryFrom<Arc<[T], A>> for Arc<[T; N], A> {
        type Error = Arc<[T], A>;
        fn try_from(boxed_slice: Arc<[T], A>) -> Result<Self, Self::Error> {
            if boxed_slice.len() == N {
                let (ptr, alloc) = Arc::into_inner_with_allocator(boxed_slice);
                Ok(unsafe { Arc::from_inner_in(ptr.cast(), alloc) })
            } else {
                Err(boxed_slice)
            }
        }
    }
    impl<T> FromIterator<T> for Arc<[T]> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            ToArcSlice::to_arc_slice(iter.into_iter())
        }
    }
    trait ToArcSlice<T>: Iterator<Item = T> + Sized {
        fn to_arc_slice(self) -> Arc<[T]>;
    }
    impl<T, I: Iterator<Item = T>> ToArcSlice<T> for I {
        default fn to_arc_slice(self) -> Arc<[T]> {
            self.collect::<Vec<T>>().into()
        }
    }
    impl<T, I: iter::TrustedLen<Item = T>> ToArcSlice<T> for I {
        fn to_arc_slice(self) -> Arc<[T]> {
            let (low, high) = self.size_hint();
            if let Some(high) = high {
                debug_assert_eq!(
                    low,
                    high,
                    "TrustedLen iterator's size hint is not exact: {:?}",
                    (low, high)
                );
                unsafe { Arc::from_iter_exact(self, low) }
            } else {
                panic!("capacity overflow");
            }
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for Arc<T, A> {
        fn borrow(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsRef<T> for Arc<T, A> {
        fn as_ref(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> Unpin for Arc<T, A> {}
    unsafe fn data_offset<T: ?Sized>(ptr: *const T) -> usize {
        unsafe { data_offset_alignment(Alignment::of_val_raw(ptr)) }
    }
    #[inline]
    fn data_offset_alignment(alignment: Alignment) -> usize {
        let layout = Layout::new::<ArcInner<()>>();
        layout.size() + layout.padding_needed_for(alignment)
    }
    struct UniqueArcUninit<T: ?Sized, A: Allocator> {
        ptr: NonNull<ArcInner<T>>,
        layout_for_value: Layout,
        alloc: Option<A>,
    }
    impl<T: ?Sized, A: Allocator> UniqueArcUninit<T, A> {
        fn new(for_value: &T, alloc: A) -> UniqueArcUninit<T, A> {
            let layout = Layout::for_value(for_value);
            let ptr = unsafe {
                Arc::allocate_for_layout(
                    layout,
                    |layout_for_arcinner| alloc.allocate(layout_for_arcinner),
                    |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const ArcInner<T>),
                )
            };
            Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) }
        }
        fn try_new(for_value: &T, alloc: A) -> Result<UniqueArcUninit<T, A>, AllocError> {
            let layout = Layout::for_value(for_value);
            let ptr = unsafe {
                Arc::try_allocate_for_layout(
                    layout,
                    |layout_for_arcinner| alloc.allocate(layout_for_arcinner),
                    |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const ArcInner<T>),
                )?
            };
            Ok(Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) })
        }
        fn data_ptr(&mut self) -> *mut T {
            let offset = data_offset_alignment(self.layout_for_value.alignment());
            unsafe { self.ptr.as_ptr().byte_add(offset) as *mut T }
        }
        unsafe fn into_arc(self) -> Arc<T, A> {
            let mut this = ManuallyDrop::new(self);
            let ptr = this.ptr.as_ptr();
            let alloc = this.alloc.take().unwrap();
            unsafe { Arc::from_ptr_in(ptr, alloc) }
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for UniqueArcUninit<T, A> {
        fn drop(&mut self) {
            unsafe {
                self.alloc.take().unwrap().deallocate(
                    self.ptr.cast(),
                    arcinner_layout_for_value_layout(self.layout_for_value),
                );
            }
        }
    }
    pub struct UniqueArc<
        T: ?Sized,
    A: Allocator = Global,
    > {
        ptr: NonNull<ArcInner<T>>,
        _marker: PhantomData<ArcInner<T>>,
        _marker2: PhantomData<*mut T>,
        alloc: A,
    }
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for UniqueArc<T, A> {}
    unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for UniqueArc<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<UniqueArc<U, A>>
        for UniqueArc<T, A>
    {
    }
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<UniqueArc<U>> for UniqueArc<T> {}
    impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for UniqueArc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for UniqueArc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized, A: Allocator> fmt::Pointer for UniqueArc<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Pointer::fmt(&(&raw const **self), f)
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for UniqueArc<T, A> {
        fn borrow(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> borrow::BorrowMut<T> for UniqueArc<T, A> {
        fn borrow_mut(&mut self) -> &mut T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsRef<T> for UniqueArc<T, A> {
        fn as_ref(&self) -> &T {
            self
        }
    }
    impl<T: ?Sized, A: Allocator> AsMut<T> for UniqueArc<T, A> {
        fn as_mut(&mut self) -> &mut T {
            self
        }
    }
    impl<T> From<T> for UniqueArc<T> {
        #[inline(always)]
        fn from(value: T) -> Self {
            Self::new(value)
        }
    }
    impl<T: ?Sized, A: Allocator> Unpin for UniqueArc<T, A> {}
    impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for UniqueArc<T, A> {
        #[inline]
        fn eq(&self, other: &Self) -> bool {
            PartialEq::eq(&**self, &**other)
        }
    }
    impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for UniqueArc<T, A> {
        #[inline(always)]
        fn partial_cmp(&self, other: &UniqueArc<T, A>) -> Option<Ordering> {
            (**self).partial_cmp(&**other)
        }
        #[inline(always)]
        fn lt(&self, other: &UniqueArc<T, A>) -> bool {
            **self < **other
        }
        #[inline(always)]
        fn le(&self, other: &UniqueArc<T, A>) -> bool {
            **self <= **other
        }
        #[inline(always)]
        fn gt(&self, other: &UniqueArc<T, A>) -> bool {
            **self > **other
        }
        #[inline(always)]
        fn ge(&self, other: &UniqueArc<T, A>) -> bool {
            **self >= **other
        }
    }
    impl<T: ?Sized + Ord, A: Allocator> Ord for UniqueArc<T, A> {
        #[inline]
        fn cmp(&self, other: &UniqueArc<T, A>) -> Ordering {
            (**self).cmp(&**other)
        }
    }
    impl<T: ?Sized + Eq, A: Allocator> Eq for UniqueArc<T, A> {}
    impl<T: ?Sized + Hash, A: Allocator> Hash for UniqueArc<T, A> {
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }
    impl<T> UniqueArc<T, Global> {
        pub fn new(value: T) -> Self {
            Self::new_in(value, Global)
        }
        pub fn try_new(value: T) -> Result<Self, AllocError> {
            Self::try_new_in(value, Global)
        }
    }
    impl<T, A: Allocator> UniqueArc<T, A> {
        pub fn new_in(data: T, alloc: A) -> Self {
            let (ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
                ArcInner {
                    strong: atomic::AtomicUsize::new(0),
                    weak: atomic::AtomicUsize::new(1),
                    data,
                },
                alloc,
            ));
            Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
        }
        pub fn try_new_in(data: T, alloc: A) -> Result<Self, AllocError> {
            let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
                ArcInner {
                    strong: atomic::AtomicUsize::new(0),
                    weak: atomic::AtomicUsize::new(1),
                    data,
                },
                alloc,
            )?);
            Ok(Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc })
        }
        pub fn unwrap_with_allocator(this: Self) -> (T, A) {
            let inner_ptr = this.ptr;
            let (data_ptr, alloc) = Self::into_raw_with_allocator(this);
            let val = unsafe { data_ptr.read() };
            drop(Weak { ptr: inner_ptr, alloc: &alloc });
            (val, alloc)
        }
        pub fn unwrap(this: Self) -> T {
            Self::unwrap_with_allocator(this).0
        }
        pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> UniqueArc<U, A> {
            if size_of::<T>() == size_of::<U>()
                && align_of::<T>() == align_of::<U>()
                && UniqueArc::weak_count(&this) == 0
            {
                unsafe {
                    let (ptr, alloc) = UniqueArc::into_raw_with_allocator(this);
                    let value = ptr.read();
                    let allocation =
                        UniqueArc::from_raw_with_allocator(ptr.cast::<mem::MaybeUninit<U>>(), alloc);
                    UniqueArc::write(allocation, f(value))
                }
            } else {
                let (val, alloc) = UniqueArc::unwrap_with_allocator(this);
                UniqueArc::new_in(f(val), alloc)
            }
        }
    }
    impl<T: ?Sized, A: Allocator> UniqueArc<T, A> {
        unsafe fn from_raw_with_allocator(ptr: *const T, alloc: A) -> Self {
            let offset = unsafe { data_offset(ptr) };
            let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> };
            Self {
                ptr: unsafe { NonNull::new_unchecked(rc_ptr) },
                _marker: PhantomData,
                _marker2: PhantomData,
                alloc,
            }
        }
        fn into_raw_with_allocator(this: Self) -> (*const T, A) {
            let this = ManuallyDrop::new(this);
            (Self::as_ptr(&*this), unsafe { ptr::read(&this.alloc) })
        }
        pub fn into_arc(this: Self) -> Arc<T, A> {
            let this = ManuallyDrop::new(this);
            let alloc: A = unsafe { ptr::read(&this.alloc) };
            unsafe {
                (*this.ptr.as_ptr()).strong.store(1, Release);
                Arc::from_inner_in(this.ptr, alloc)
            }
        }
        fn weak_count(this: &Self) -> usize {
            this.inner().weak.load(Acquire) - 1
        }
        fn inner(&self) -> &ArcInner<T> {
            unsafe { self.ptr.as_ref() }
        }
        fn as_ptr(this: &Self) -> *const T {
            let ptr: *mut ArcInner<T> = NonNull::as_ptr(this.ptr);
            unsafe { &raw mut (*ptr).data }
        }
        #[inline]
        fn into_inner_with_allocator(this: Self) -> (NonNull<ArcInner<T>>, A) {
            let this = mem::ManuallyDrop::new(this);
            (this.ptr, unsafe { ptr::read(&this.alloc) })
        }
        #[inline]
        unsafe fn from_inner_in(ptr: NonNull<ArcInner<T>>, alloc: A) -> Self {
            Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
        }
    }
    impl<T: ?Sized, A: AllocatorClone> UniqueArc<T, A> {
        pub fn downgrade(this: &Self) -> Weak<T, A> {
            let old_size = unsafe { (*this.ptr.as_ptr()).weak.fetch_add(1, Relaxed) };
            if old_size > MAX_REFCOUNT {
                intrinsics::abort_immediate();
            }
            Weak { ptr: this.ptr, alloc: this.alloc.clone() }
        }
    }
    impl<T, A: Allocator> UniqueArc<mem::MaybeUninit<T>, A> {
        pub fn write(mut this: Self, value: T) -> UniqueArc<T, A> {
            unsafe {
                this.write(value);
                this.assume_init()
            }
        }
        pub unsafe fn assume_init(self) -> UniqueArc<T, A> {
            let (ptr, alloc) = UniqueArc::into_inner_with_allocator(self);
            unsafe { UniqueArc::from_inner_in(ptr.cast(), alloc) }
        }
    }
    impl<T: ?Sized, A: Allocator> Deref for UniqueArc<T, A> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &self.ptr.as_ref().data }
        }
    }
    unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for UniqueArc<T, A> {}
    impl<T: ?Sized, A: Allocator> DerefMut for UniqueArc<T, A> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut (*self.ptr.as_ptr()).data }
        }
    }
    impl<T: ?Sized, A: Allocator> Drop for UniqueArc<T, A> {
        fn drop(&mut self) {
            let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };
            unsafe { ptr::drop_in_place(&mut (*self.ptr.as_ptr()).data) };
        }
    }
    unsafe impl<T: ?Sized + Allocator, A: Allocator> Allocator for Arc<T, A> {
        #[inline]
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            (**self).allocate(layout)
        }
        #[inline]
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            (**self).allocate_zeroed(layout)
        }
        #[inline]
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
            unsafe { (**self).deallocate(ptr, layout) }
        }
        #[inline]
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow(ptr, old_layout, new_layout) }
        }
        #[inline]
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
        }
        #[inline]
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { (**self).shrink(ptr, old_layout, new_layout) }
        }
    }
    impl<T: ?Sized + Allocator, A: Allocator> AllocatorNightly for Arc<T, A> {}
    unsafe impl<T: Allocator + ?Sized, A: AllocatorClone> AllocatorClone for Arc<T, A> {}
}
