// `Vec`, `Cow` and their like, from library/alloc of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0). Changed where our core has less, and what is called often calls less: nothing is inlined.
pub mod collections {
    use crate::{alloc::{Layout, LayoutError}, fmt};
    pub use crate::{binary_heap, linked_list, vec_deque, binary_heap::BinaryHeap, btree::{map::BTreeMap, set::BTreeSet}, linked_list::LinkedList, vec_deque::VecDeque};
    pub mod btree_map { pub use crate::btree::map::*; }
    pub mod btree_set { pub use crate::btree::set::*; }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct TryReserveError {
        kind: TryReserveErrorKind,
    }
    impl TryReserveError {
        #[inline]
        pub const fn kind(&self) -> TryReserveErrorKind {
            self.kind.clone()
        }
    }
    #[derive(PartialEq, Eq, Debug)]
    pub enum TryReserveErrorKind {
        CapacityOverflow,
        AllocError {
            layout: Layout,
            non_exhaustive: (),
        },
    }
    impl Clone for TryReserveErrorKind {
        fn clone(&self) -> Self {
            match self {
                TryReserveErrorKind::CapacityOverflow => TryReserveErrorKind::CapacityOverflow,
                TryReserveErrorKind::AllocError { layout, non_exhaustive: () } => {
                    TryReserveErrorKind::AllocError { layout: *layout, non_exhaustive: () }
                }
            }
        }
    }
    impl From<TryReserveErrorKind> for TryReserveError {
        #[inline]
        fn from(kind: TryReserveErrorKind) -> Self {
            Self { kind }
        }
    }
    impl From<LayoutError> for TryReserveErrorKind {
        #[inline]
        fn from(_: LayoutError) -> Self {
            TryReserveErrorKind::CapacityOverflow
        }
    }
    impl fmt::Display for TryReserveError {
        fn fmt(
            &self,
            fmt: &mut crate::fmt::Formatter<'_>,
        ) -> crate::result::Result<(), crate::fmt::Error> {
            fmt.write_str("memory allocation failed")?;
            let reason = match self.kind {
                TryReserveErrorKind::CapacityOverflow => {
                    " because the computed capacity exceeded the collection's maximum"
                }
                TryReserveErrorKind::AllocError { .. } => {
                    " because the memory allocator returned an error"
                }
            };
            fmt.write_str(reason)
        }
    }
    pub(crate) mod retain {
        use crate::{cmp, hint, mem, ptr};
        #[inline]
        unsafe fn slot<T>(front: *mut T, front_len: usize, back: *mut T, index: usize) -> *mut T {
            unsafe { if index < front_len { front.add(index) } else { back.add(index - front_len) } }
        }
        #[inline]
        pub(crate) unsafe fn retain_raw<const SINGLE_REGION: bool, T, F>(
            front: *mut T,
            front_len: usize,
            back: *mut T,
            total_len: &mut usize,
            mut f: F,
        ) where
            F: FnMut(&mut T) -> bool,
        {
            let original_len = *total_len;
            if original_len == 0 {
                return;
            }
            let front_len = if SINGLE_REGION { original_len } else { front_len };
            struct PanicGuard<'a, const SINGLE_REGION: bool, T> {
                front: *mut T,
                front_len: usize,
                back: *mut T,
                total_len: &'a mut usize,
                read: usize,
                write: usize,
                original_len: usize,
            }
            impl<const SINGLE_REGION: bool, T> Drop for PanicGuard<'_, SINGLE_REGION, T> {
                #[inline]
                #[cold]
                fn drop(&mut self) {
                    let remaining = self.original_len - self.read;
                    if SINGLE_REGION {
                        unsafe {
                            ptr::copy(self.front.add(self.read), self.front.add(self.write), remaining)
                        };
                    } else {
                        for i in 0..remaining {
                            unsafe {
                                ptr::copy_nonoverlapping(
                                    slot(self.front, self.front_len, self.back, self.read + i),
                                    slot(self.front, self.front_len, self.back, self.write + i),
                                    1,
                                )
                            };
                        }
                    }
                    *self.total_len = self.write + remaining;
                }
            }
            #[inline]
            unsafe fn first_rejected<T, F>(base: *mut T, n: usize, f: &mut F) -> Option<usize>
            where
                F: FnMut(&mut T) -> bool,
            {
                for i in 0..n {
                    if hint::unlikely(!f(unsafe { &mut *base.add(i) })) {
                        return Some(i);
                    }
                }
                None
            }
            #[inline]
            unsafe fn compact<const SINGLE_REGION: bool, T, F>(
                g: &mut PanicGuard<'_, SINGLE_REGION, T>,
                end: usize,
                src: *mut T,
                dst: *mut T,
                f: &mut F,
            ) where
                F: FnMut(&mut T) -> bool,
            {
                let src_start = g.read;
                let dst_start = g.write;
                while g.read < end {
                    let cur = unsafe { &mut *src.add(g.read - src_start) };
                    if !f(cur) {
                        g.read += 1;
                        unsafe { ptr::drop_in_place(cur) };
                    } else {
                        unsafe { ptr::copy_nonoverlapping(cur, dst.add(g.write - dst_start), 1) };
                        g.write += 1;
                        g.read += 1;
                    }
                }
            }
            let back_len = original_len - front_len;
            let (read, rejected) = unsafe {
                if let Some(n) = first_rejected(front, front_len, &mut f) {
                    (n, front.add(n))
                } else if let Some(n) = first_rejected(back, back_len, &mut f) {
                    (front_len + n, back.add(n))
                } else {
                    return;
                }
            };
            let mut g: PanicGuard<'_, SINGLE_REGION, T> =
                PanicGuard { front, back, front_len, total_len, read: read + 1, write: read, original_len };
            unsafe { ptr::drop_in_place(rejected) };
            if g.read < front_len {
                let (read, write) = (g.read, g.write);
                unsafe { compact(&mut g, front_len, front.add(read), front.add(write), &mut f) };
            }
            while g.write < front_len && g.read < original_len {
                let end = g.read + cmp::min(original_len - g.read, front_len - g.write);
                let (read, write) = (g.read, g.write);
                unsafe { compact(&mut g, end, back.add(read - front_len), front.add(write), &mut f) };
            }
            if g.read < original_len {
                let (read, write) = (g.read, g.write);
                unsafe {
                    compact(
                        &mut g,
                        original_len,
                        back.add(read - front_len),
                        back.add(write - front_len),
                        &mut f,
                    )
                };
            }
            *g.total_len = g.write;
            mem::forget(g);
        }
    }
}
pub(crate) mod borrow_alloc {
    use crate::{borrow::{Borrow, BorrowMut}, cmp::Ordering, fmt, hash::{Hash, Hasher}, ops::{Add, AddAssign, Deref}, string::String};
    use Cow::*;

    pub trait ToOwned {
        type Owned: Borrow<Self>;
        fn to_owned(&self) -> Self::Owned;
        fn clone_into(&self, target: &mut Self::Owned) {
            *target = self.to_owned();
        }
    }
    impl<T> ToOwned for T
    where
        T: Clone,
    {
        type Owned = T;
        fn to_owned(&self) -> T {
            self.clone()
        }
        fn clone_into(&self, target: &mut T) {
            target.clone_from(self);
        }
    }
    pub enum Cow<'a, B: ?Sized + 'a>
    where
        B: ToOwned,
    {
        Borrowed(&'a B),
        Owned(<B as ToOwned>::Owned),
    }
    impl<'a, B: ?Sized + ToOwned> Borrow<B> for Cow<'a, B>
    {
        fn borrow(&self) -> &B {
            self
        }
    }
    impl<B: ?Sized + ToOwned> Clone for Cow<'_, B> {
        fn clone(&self) -> Self {
            match *self {
                Borrowed(b) => Borrowed(b),
                Owned(ref o) => {
                    let b: &B = o.borrow();
                    Owned(b.to_owned())
                }
            }
        }
        fn clone_from(&mut self, source: &Self) {
            match (self, source) {
                (&mut Owned(ref mut dest), &Owned(ref o)) => o.borrow().clone_into(dest),
                (t, s) => *t = s.clone(),
            }
        }
    }
    impl<B: ?Sized + ToOwned> Cow<'_, B> {
        pub const fn is_borrowed(c: &Self) -> bool {
            match *c {
                Borrowed(_) => true,
                Owned(_) => false,
            }
        }
        pub const fn is_owned(c: &Self) -> bool {
            !Cow::is_borrowed(c)
        }
        #[inline]
        pub fn to_mut(&mut self) -> &mut <B as ToOwned>::Owned {
            match *self {
                Borrowed(borrowed) => {
                    *self = Owned(borrowed.to_owned());
                    match *self {
                        Borrowed(..) => unreachable!(),
                        Owned(ref mut owned) => owned,
                    }
                }
                Owned(ref mut owned) => owned,
            }
        }
        pub fn into_owned(self) -> <B as ToOwned>::Owned {
            match self {
                Borrowed(borrowed) => borrowed.to_owned(),
                Owned(owned) => owned,
            }
        }
    }
    impl<B: ?Sized + ToOwned> Deref for Cow<'_, B>
    {
        type Target = B;
        fn deref(&self) -> &B {
            match *self {
                Borrowed(borrowed) => borrowed,
                Owned(ref owned) => owned.borrow(),
            }
        }
    }
    impl<B: ?Sized> Eq for Cow<'_, B> where B: Eq + ToOwned {}
    impl<B: ?Sized> Ord for Cow<'_, B>
    where
        B: Ord + ToOwned,
    {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            Ord::cmp(&**self, &**other)
        }
    }
    impl<'a, 'b, B: ?Sized, C: ?Sized> PartialEq<Cow<'b, C>> for Cow<'a, B>
    where
        B: PartialEq<C> + ToOwned,
        C: ToOwned,
    {
        #[inline]
        fn eq(&self, other: &Cow<'b, C>) -> bool {
            PartialEq::eq(&**self, &**other)
        }
    }
    impl<'a, B: ?Sized> PartialOrd for Cow<'a, B>
    where
        B: PartialOrd + ToOwned,
    {
        #[inline]
        fn partial_cmp(&self, other: &Cow<'a, B>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&**self, &**other)
        }
    }
    impl<B: ?Sized> fmt::Debug for Cow<'_, B>
    where
        B: fmt::Debug + ToOwned<Owned: fmt::Debug>,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                Borrowed(ref b) => fmt::Debug::fmt(b, f),
                Owned(ref o) => fmt::Debug::fmt(o, f),
            }
        }
    }
    impl<B: ?Sized> fmt::Display for Cow<'_, B>
    where
        B: fmt::Display + ToOwned<Owned: fmt::Display>,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match *self {
                Borrowed(ref b) => fmt::Display::fmt(b, f),
                Owned(ref o) => fmt::Display::fmt(o, f),
            }
        }
    }
    impl<B: ?Sized> Default for Cow<'_, B>
    where
        B: ToOwned<Owned: Default>,
    {
        fn default() -> Self {
            Owned(<B as ToOwned>::Owned::default())
        }
    }
    impl<B: ?Sized> Hash for Cow<'_, B>
    where
        B: Hash + ToOwned,
    {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&**self, state)
        }
    }
    impl<T: ?Sized + ToOwned> AsRef<T> for Cow<'_, T>
    {
        fn as_ref(&self) -> &T {
            self
        }
    }
    impl<'a> Add<&'a str> for Cow<'a, str> {
        type Output = Cow<'a, str>;
        #[inline]
        fn add(mut self, rhs: &'a str) -> Self::Output {
            self += rhs;
            self
        }
    }
    impl<'a> Add<Cow<'a, str>> for Cow<'a, str> {
        type Output = Cow<'a, str>;
        #[inline]
        fn add(mut self, rhs: Cow<'a, str>) -> Self::Output {
            self += rhs;
            self
        }
    }
    impl<'a> AddAssign<&'a str> for Cow<'a, str> {
        fn add_assign(&mut self, rhs: &'a str) {
            if self.is_empty() {
                *self = Cow::Borrowed(rhs)
            } else if !rhs.is_empty() {
                if let Cow::Borrowed(lhs) = *self {
                    let mut s = String::with_capacity(lhs.len() + rhs.len());
                    s.push_str(lhs);
                    *self = Cow::Owned(s);
                }
                self.to_mut().push_str(rhs);
            }
        }
    }
    impl<'a> AddAssign<Cow<'a, str>> for Cow<'a, str> {
        fn add_assign(&mut self, rhs: Cow<'a, str>) {
            if self.is_empty() {
                *self = rhs
            } else if !rhs.is_empty() {
                if let Cow::Borrowed(lhs) = *self {
                    let mut s = String::with_capacity(lhs.len() + rhs.len());
                    s.push_str(lhs);
                    *self = Cow::Owned(s);
                }
                self.to_mut().push_str(&rhs);
            }
        }
    }
}
pub(crate) mod raw_vec {
    use crate::{alloc::{handle_alloc_error, Allocator, Global, Layout}, boxed::Box, cmp, collections::{TryReserveError, TryReserveErrorKind::*}, hint, marker::PhantomData, mem::{Alignment, ManuallyDrop, MaybeUninit, SizedTypeProperties}, ptr::{self, NonNull}};
    const fn capacity_overflow() -> ! {
        panic!("capacity overflow");
    }
    enum AllocInit {
        Uninitialized,
        Zeroed,
    }
    type Cap = usize;
    const ZERO_CAP: Cap = 0;
    const unsafe fn new_cap<T>(cap: usize) -> Cap {
        if T::IS_ZST { ZERO_CAP } else { cap }
    }
    pub(crate) struct RawVec<T, A: Allocator = Global> {
        pub(crate) inner: RawVecInner<A>,
        _marker: PhantomData<T>,
    }
    pub(crate) struct RawVecInner<A: Allocator = Global> {
        pub(crate) ptr: NonNull<u8>,
        pub(crate) cap: Cap,
        alloc: A,
    }
    unsafe impl<A: Allocator + Send> Send for RawVecInner<A> {}
    unsafe impl<A: Allocator + Sync> Sync for RawVecInner<A> {}
    impl<T> RawVec<T, Global> {
        pub(crate) const fn new() -> Self {
            Self::new_in(Global)
        }
        #[inline]
        pub(crate) fn with_capacity(capacity: usize) -> Self {
            Self { inner: RawVecInner::with_capacity(capacity, T::LAYOUT), _marker: PhantomData }
        }
        #[inline]
        pub(crate) fn with_capacity_zeroed(capacity: usize) -> Self {
            Self {
                inner: RawVecInner::with_capacity_zeroed_in(capacity, Global, T::LAYOUT),
                _marker: PhantomData,
            }
        }
    }
    impl RawVecInner<Global> {
        #[inline]
        fn with_capacity(capacity: usize, elem_layout: Layout) -> Self {
            match Self::try_allocate_in(capacity, AllocInit::Uninitialized, Global, elem_layout) {
                Ok(res) => res,
                Err(err) => handle_error(err),
            }
        }
    }
    const fn min_non_zero_cap(size: usize) -> usize {
        if size == 1 {
            8
        } else if size <= 1024 {
            4
        } else {
            1
        }
    }
    impl<T, A: Allocator> RawVec<T, A> {
        #[inline]
        pub(crate) fn with_capacity_in(capacity: usize, alloc: A) -> Self {
            Self {
                inner: RawVecInner::with_capacity_in(capacity, alloc, T::LAYOUT),
                _marker: PhantomData,
            }
        }
        #[inline(never)]
        pub(crate) fn grow_one(&mut self) {
            unsafe { self.inner.grow_one(T::LAYOUT) }
        }
    }
    impl<T, A: Allocator> RawVec<T, A> {
        pub(crate) const MIN_NON_ZERO_CAP: usize = min_non_zero_cap(size_of::<T>());
        #[inline]
        pub(crate) const fn new_in(alloc: A) -> Self {
            const { assert!(T::LAYOUT.size() % T::LAYOUT.align() == 0) };
            Self { inner: RawVecInner::new_in(alloc, Alignment::of::<T>()), _marker: PhantomData }
        }
        #[inline]
        pub(crate) fn try_with_capacity_in(capacity: usize, alloc: A) -> Result<Self, TryReserveError> {
            match RawVecInner::try_with_capacity_in(capacity, alloc, T::LAYOUT) {
                Ok(inner) => Ok(Self { inner, _marker: PhantomData }),
                Err(e) => Err(e),
            }
        }
        #[inline]
        pub(crate) fn with_capacity_zeroed_in(capacity: usize, alloc: A) -> Self {
            Self {
                inner: RawVecInner::with_capacity_zeroed_in(capacity, alloc, T::LAYOUT),
                _marker: PhantomData,
            }
        }
        pub(crate) unsafe fn into_box(self, len: usize) -> Box<[MaybeUninit<T>], A> {
            debug_assert!(
                len <= self.capacity(),
                "`len` must be smaller than or equal to `self.capacity()`"
            );
            let me = ManuallyDrop::new(self);
            let slice = me.ptr().cast::<MaybeUninit<T>>().cast_slice(len);
            unsafe { Box::from_raw_in(slice, ptr::read(&me.inner.alloc)) }
        }
        #[inline]
        pub(crate) const unsafe fn from_raw_parts_in(ptr: *mut T, capacity: usize, alloc: A) -> Self {
            unsafe {
                let ptr = ptr.cast();
                let capacity = new_cap::<T>(capacity);
                Self {
                    inner: RawVecInner::from_raw_parts_in(ptr, capacity, alloc),
                    _marker: PhantomData,
                }
            }
        }
        #[inline]
        pub(crate) const unsafe fn from_nonnull_in(ptr: NonNull<T>, capacity: usize, alloc: A) -> Self {
            unsafe {
                let ptr = ptr.cast();
                let capacity = new_cap::<T>(capacity);
                Self { inner: RawVecInner::from_nonnull_in(ptr, capacity, alloc), _marker: PhantomData }
            }
        }
        #[inline]
        pub(crate) const fn ptr(&self) -> *mut T {
            self.inner.ptr.as_ptr() as *mut T
        }
        #[inline]
        pub(crate) const fn non_null(&self) -> NonNull<T> {
            self.inner.ptr.cast()
        }
        #[inline]
        pub(crate) const fn capacity(&self) -> usize {
            if T::IS_ZST { usize::MAX } else { self.inner.cap }
        }
        #[inline]
        pub(crate) const fn allocator(&self) -> &A {
            &self.inner.alloc
        }
        #[inline]
        pub(crate) fn reserve(&mut self, len: usize, additional: usize) {
            unsafe { self.inner.reserve(len, additional, T::LAYOUT) }
        }
        pub(crate) fn try_reserve(
            &mut self,
            len: usize,
            additional: usize,
        ) -> Result<(), TryReserveError> {
            unsafe { self.inner.try_reserve(len, additional, T::LAYOUT) }
        }
        pub(crate) fn reserve_exact(&mut self, len: usize, additional: usize) {
            unsafe { self.inner.reserve_exact(len, additional, T::LAYOUT) }
        }
        pub(crate) fn try_reserve_exact(
            &mut self,
            len: usize,
            additional: usize,
        ) -> Result<(), TryReserveError> {
            unsafe { self.inner.try_reserve_exact(len, additional, T::LAYOUT) }
        }
        #[inline]
        pub(crate) fn shrink_to_fit(&mut self, cap: usize) {
            unsafe { self.inner.shrink_to_fit(cap, T::LAYOUT) }
        }
        #[inline]
        pub(crate) fn try_shrink_to_fit(&mut self, cap: usize) -> Result<(), TryReserveError> {
            unsafe { self.inner.try_shrink_to_fit(cap, T::LAYOUT) }
        }
    }
    impl<T, A: Allocator> Drop for RawVec<T, A> {
        fn drop(&mut self) {
            unsafe { self.inner.deallocate(T::LAYOUT) }
        }
    }
    impl<A: Allocator> RawVecInner<A> {
        #[inline]
        fn with_capacity_in(capacity: usize, alloc: A, elem_layout: Layout) -> Self {
            match Self::try_allocate_in(capacity, AllocInit::Uninitialized, alloc, elem_layout) {
                Ok(this) => {
                    unsafe {
                        hint::assert_unchecked(!this.needs_to_grow(0, capacity, elem_layout));
                    }
                    this
                }
                Err(err) => handle_error(err),
            }
        }
        fn try_allocate_in(
            capacity: usize,
            init: AllocInit,
            alloc: A,
            elem_layout: Layout,
        ) -> Result<Self, TryReserveError> {
            let layout = match layout_array(capacity, elem_layout) {
                Ok(layout) => layout,
                Err(_) => return Err(CapacityOverflow.into()),
            };
            if layout.size() == 0 {
                return Ok(Self::new_in(alloc, elem_layout.alignment()));
            }
            let result = match init {
                AllocInit::Uninitialized => alloc.allocate(layout),
                AllocInit::Zeroed => alloc.allocate_zeroed(layout),
            };
            let ptr = match result {
                Ok(ptr) => ptr,
                Err(_) => return Err(AllocError { layout, non_exhaustive: () }.into()),
            };
            Ok(Self {
                ptr: ptr.cast(),
                cap: capacity,
                alloc,
            })
        }
        #[inline]
        unsafe fn grow_one(&mut self, elem_layout: Layout) {
            if let Err(err) = unsafe { self.grow_amortized(self.cap, 1, elem_layout) } {
                handle_error(err);
            }
        }
        unsafe fn grow_amortized(
            &mut self,
            len: usize,
            additional: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            debug_assert!(additional > 0);
            if elem_layout.size() == 0 {
                return Err(CapacityOverflow.into());
            }
            let required_cap = len.checked_add(additional).ok_or(CapacityOverflow)?;
            let cap = cmp::max(self.cap * 2, required_cap);
            let cap = cmp::max(min_non_zero_cap(elem_layout.size()), cap);
            let ptr = unsafe { self.finish_grow(cap, elem_layout)? };
            unsafe { self.set_ptr_and_cap(ptr, cap) };
            Ok(())
        }
        #[cold]
        unsafe fn finish_grow(
            &self,
            cap: usize,
            elem_layout: Layout,
        ) -> Result<NonNull<[u8]>, TryReserveError> {
            let new_layout = layout_array(cap, elem_layout)?;
            let memory = if let Some((ptr, old_layout)) = unsafe { self.current_memory(elem_layout) } {
                debug_assert!(old_layout.align() == new_layout.align());
                unsafe {
                    hint::assert_unchecked(old_layout.align() == new_layout.align());
                    self.alloc.grow(ptr, old_layout, new_layout)
                }
            } else {
                self.alloc.allocate(new_layout)
            };
            memory.map_err(|_| AllocError { layout: new_layout, non_exhaustive: () }.into())
        }
    }
    impl<A: Allocator> RawVecInner<A> {
        #[inline]
        const fn new_in(alloc: A, align: Alignment) -> Self {
            let ptr = unsafe { NonNull::new_unchecked(align.as_usize() as *mut u8) };
            Self { ptr, cap: ZERO_CAP, alloc }
        }
        #[inline]
        fn try_with_capacity_in(
            capacity: usize,
            alloc: A,
            elem_layout: Layout,
        ) -> Result<Self, TryReserveError> {
            Self::try_allocate_in(capacity, AllocInit::Uninitialized, alloc, elem_layout)
        }
        #[inline]
        fn with_capacity_zeroed_in(capacity: usize, alloc: A, elem_layout: Layout) -> Self {
            match Self::try_allocate_in(capacity, AllocInit::Zeroed, alloc, elem_layout) {
                Ok(res) => res,
                Err(err) => handle_error(err),
            }
        }
        #[inline]
        const unsafe fn from_raw_parts_in(ptr: *mut u8, cap: Cap, alloc: A) -> Self {
            Self { ptr: unsafe { NonNull::new_unchecked(ptr) }, cap, alloc }
        }
        #[inline]
        const unsafe fn from_nonnull_in(ptr: NonNull<u8>, cap: Cap, alloc: A) -> Self {
            Self { ptr, cap, alloc }
        }
        #[inline]
        const fn capacity(&self, elem_size: usize) -> usize {
            if elem_size == 0 { usize::MAX } else { self.cap }
        }
        #[inline]
        const unsafe fn current_memory(&self, elem_layout: Layout) -> Option<(NonNull<u8>, Layout)> {
            if elem_layout.size() == 0 || self.cap == 0 {
                None
            } else {
                unsafe {
                    let alloc_size = elem_layout.size().unchecked_mul(self.cap);
                    let layout = Layout::from_size_align_unchecked(alloc_size, elem_layout.align());
                    Some((self.ptr, layout))
                }
            }
        }
        #[inline]
        unsafe fn reserve(&mut self, len: usize, additional: usize, elem_layout: Layout) {
            #[cold]
            unsafe fn do_reserve_and_handle<A: Allocator>(
                slf: &mut RawVecInner<A>,
                len: usize,
                additional: usize,
                elem_layout: Layout,
            ) {
                if let Err(err) = unsafe { slf.grow_amortized(len, additional, elem_layout) } {
                    handle_error(err);
                }
            }
            if self.needs_to_grow(len, additional, elem_layout) {
                unsafe {
                    do_reserve_and_handle(self, len, additional, elem_layout);
                }
            }
        }
        unsafe fn try_reserve(
            &mut self,
            len: usize,
            additional: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            if self.needs_to_grow(len, additional, elem_layout) {
                unsafe {
                    self.grow_amortized(len, additional, elem_layout)?;
                }
            }
            unsafe {
                hint::assert_unchecked(!self.needs_to_grow(len, additional, elem_layout));
            }
            Ok(())
        }
        unsafe fn reserve_exact(&mut self, len: usize, additional: usize, elem_layout: Layout) {
            if let Err(err) = unsafe { self.try_reserve_exact(len, additional, elem_layout) } {
                handle_error(err);
            }
        }
        unsafe fn try_reserve_exact(
            &mut self,
            len: usize,
            additional: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            if self.needs_to_grow(len, additional, elem_layout) {
                unsafe {
                    self.grow_exact(len, additional, elem_layout)?;
                }
            }
            unsafe {
                hint::assert_unchecked(!self.needs_to_grow(len, additional, elem_layout));
            }
            Ok(())
        }
        #[inline]
        unsafe fn shrink_to_fit(&mut self, cap: usize, elem_layout: Layout) {
            if let Err(err) = unsafe { self.shrink(cap, elem_layout) } {
                handle_error(err);
            }
        }
        unsafe fn try_shrink_to_fit(
            &mut self,
            cap: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            unsafe { self.shrink(cap, elem_layout) }
        }
        #[inline]
        const fn needs_to_grow(&self, len: usize, additional: usize, elem_layout: Layout) -> bool {
            additional > self.capacity(elem_layout.size()).wrapping_sub(len)
        }
        #[inline]
        const unsafe fn set_ptr_and_cap(&mut self, ptr: NonNull<[u8]>, cap: usize) {
            self.ptr = ptr.cast();
            self.cap = cap;
        }
        unsafe fn grow_exact(
            &mut self,
            len: usize,
            additional: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            if elem_layout.size() == 0 {
                return Err(CapacityOverflow.into());
            }
            let cap = len.checked_add(additional).ok_or(CapacityOverflow)?;
            let ptr = unsafe { self.finish_grow(cap, elem_layout)? };
            unsafe { self.set_ptr_and_cap(ptr, cap) };
            Ok(())
        }
        #[inline]
        unsafe fn shrink(&mut self, cap: usize, elem_layout: Layout) -> Result<(), TryReserveError> {
            assert!(cap <= self.capacity(elem_layout.size()), "Tried to shrink to a larger capacity");
            unsafe { self.shrink_unchecked(cap, elem_layout) }
        }
        unsafe fn shrink_unchecked(
            &mut self,
            cap: usize,
            elem_layout: Layout,
        ) -> Result<(), TryReserveError> {
            let Some((ptr, layout)) = (unsafe { self.current_memory(elem_layout) }) else {
                return Ok(());
            };
            if cap == 0 {
                unsafe { self.alloc.deallocate(ptr, layout) };
                self.ptr = unsafe { NonNull::new_unchecked(elem_layout.align() as *mut u8) };
                self.cap = ZERO_CAP;
            } else {
                let ptr = unsafe {
                    let new_size = elem_layout.size().unchecked_mul(cap);
                    let new_layout = Layout::from_size_align_unchecked(new_size, layout.align());
                    self.alloc
                        .shrink(ptr, layout, new_layout)
                        .map_err(|_| AllocError { layout: new_layout, non_exhaustive: () })?
                };
                unsafe {
                    self.set_ptr_and_cap(ptr, cap);
                }
            }
            Ok(())
        }
    }
    impl<A: Allocator> RawVecInner<A> {
        unsafe fn deallocate(&mut self, elem_layout: Layout) {
            if let Some((ptr, layout)) = unsafe { self.current_memory(elem_layout) } {
                unsafe {
                    self.alloc.deallocate(ptr, layout);
                }
            }
        }
    }
    #[cold]
    const fn handle_error(e: TryReserveError) -> ! {
        match e.kind() {
            CapacityOverflow => capacity_overflow(),
            AllocError { layout, .. } => handle_alloc_error(layout),
        }
    }
    #[inline]
    const fn layout_array(cap: usize, elem_layout: Layout) -> Result<Layout, TryReserveError> {
        debug_assert!(elem_layout.size() == elem_layout.pad_to_align().size());
        elem_layout.repeat_packed(cap).map_err(|_| CapacityOverflow.into())
    }
}
pub mod vec {
    use crate::{alloc::{Allocator, AllocatorNightly, Global}, borrow::{Cow, ToOwned}, boxed::Box, clone::TrivialClone, cmp::{self, Ordering}, collections::{retain::retain_raw, TryReserveError}, fmt, hash::{Hash, Hasher}, hint, iter::{self, Extend, FusedIterator, TrustedLen}, marker::PhantomData, mem::{self, ManuallyDrop, MaybeUninit, SizedTypeProperties}, ops::{self, Deref, DerefMut, Index, IndexMut, Range, RangeBounds}, ptr::{self, NonNull}, raw_vec::RawVec, slice::{self, SliceIndex}};

    pub struct Vec<T, A: Allocator = Global> {
        buf: RawVec<T, A>,
        len: usize,
    }
    impl<T> Vec<T> {
        #[inline]
        pub const fn new() -> Self {
            Vec { buf: RawVec::new(), len: 0 }
        }
        #[inline]
        pub fn with_capacity(capacity: usize) -> Self {
            Self::with_capacity_in(capacity, Global)
        }
        #[inline]
        pub fn try_with_capacity(capacity: usize) -> Result<Self, TryReserveError> {
            Self::try_with_capacity_in(capacity, Global)
        }
        #[inline]
        pub const unsafe fn from_raw_parts(ptr: *mut T, length: usize, capacity: usize) -> Self {
            unsafe { Self::from_raw_parts_in(ptr, length, capacity, Global) }
        }
        #[inline]
        pub const unsafe fn from_parts(ptr: NonNull<T>, length: usize, capacity: usize) -> Self {
            unsafe { Self::from_parts_in(ptr, length, capacity, Global) }
        }
        #[inline]
        pub fn from_fn<F>(length: usize, f: F) -> Self
        where
            F: FnMut(usize) -> T,
        {
            (0..length).map(f).collect()
        }
        pub const fn into_raw_parts(self) -> (*mut T, usize, usize) {
            let mut me = ManuallyDrop::new(self);
            (me.as_mut_ptr(), me.len(), me.capacity())
        }
        pub const fn into_parts(self) -> (NonNull<T>, usize, usize) {
            let (ptr, len, capacity) = self.into_raw_parts();
            (unsafe { NonNull::new_unchecked(ptr) }, len, capacity)
        }
    }
    impl<T, A: Allocator> Vec<T, A> {
        #[inline]
        pub fn with_capacity_in(capacity: usize, alloc: A) -> Self {
            Vec { buf: RawVec::with_capacity_in(capacity, alloc), len: 0 }
        }
        #[inline]
        pub fn push(&mut self, value: T) {
            let len = self.len;
            if len == self.buf.capacity() {
                self.buf.grow_one();
            }
            unsafe {
                ptr::write((self.buf.inner.ptr.as_ptr() as *mut T).add(len), value);
            }
            self.len = len + 1;
        }
        #[inline]
        pub fn push_mut(&mut self, value: T) -> &mut T {
            let len = self.len;
            if len == self.buf.capacity() {
                self.buf.grow_one();
            }
            unsafe {
                let end = self.as_mut_ptr().add(len);
                ptr::write(end, value);
                self.len = len + 1;
                &mut *end
            }
        }
    }
    impl<T, A: Allocator> Vec<T, A> {
        #[inline]
        pub const fn new_in(alloc: A) -> Self {
            Vec { buf: RawVec::new_in(alloc), len: 0 }
        }
        #[inline]
        pub fn try_with_capacity_in(capacity: usize, alloc: A) -> Result<Self, TryReserveError> {
            Ok(Vec { buf: RawVec::try_with_capacity_in(capacity, alloc)?, len: 0 })
        }
        #[inline]
        pub const unsafe fn from_raw_parts_in(
            ptr: *mut T,
            length: usize,
            capacity: usize,
            alloc: A,
        ) -> Self {
            unsafe { Vec { buf: RawVec::from_raw_parts_in(ptr, capacity, alloc), len: length } }
        }
        #[inline]
        pub const unsafe fn from_parts_in(
            ptr: NonNull<T>,
            length: usize,
            capacity: usize,
            alloc: A,
        ) -> Self {
            unsafe { Vec { buf: RawVec::from_nonnull_in(ptr, capacity, alloc), len: length } }
        }
        pub const fn into_raw_parts_with_allocator(self) -> (*mut T, usize, usize, A) {
            let mut me = ManuallyDrop::new(self);
            let len = me.len();
            let capacity = me.capacity();
            let ptr = me.as_mut_ptr();
            let alloc = unsafe { ptr::read(me.allocator()) };
            (ptr, len, capacity, alloc)
        }
        pub const fn into_parts_with_allocator(self) -> (NonNull<T>, usize, usize, A) {
            let (ptr, len, capacity, alloc) = self.into_raw_parts_with_allocator();
            (unsafe { NonNull::new_unchecked(ptr) }, len, capacity, alloc)
        }
        #[inline]
        pub const fn capacity(&self) -> usize {
            self.buf.capacity()
        }
        pub fn reserve(&mut self, additional: usize) {
            self.buf.reserve(self.len, additional);
        }
        pub fn reserve_exact(&mut self, additional: usize) {
            self.buf.reserve_exact(self.len, additional);
        }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.buf.try_reserve(self.len, additional)
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.buf.try_reserve_exact(self.len, additional)
        }
        #[inline]
        pub fn shrink_to_fit(&mut self) {
            if self.capacity() > self.len {
                self.buf.shrink_to_fit(self.len);
            }
        }
        pub fn shrink_to(&mut self, min_capacity: usize) {
            if self.capacity() > min_capacity {
                self.buf.shrink_to_fit(cmp::max(self.len, min_capacity));
            }
        }
        #[inline]
        pub fn try_shrink_to_fit(&mut self) -> Result<(), TryReserveError> {
            if self.capacity() > self.len { self.buf.try_shrink_to_fit(self.len) } else { Ok(()) }
        }
        #[inline]
        pub fn try_shrink_to(&mut self, min_capacity: usize) -> Result<(), TryReserveError> {
            if self.capacity() > min_capacity {
                self.buf.try_shrink_to_fit(cmp::max(self.len, min_capacity))
            } else {
                Ok(())
            }
        }
        pub fn into_boxed_slice(mut self) -> Box<[T], A> {
            self.shrink_to_fit();
            let me = ManuallyDrop::new(self);
            unsafe {
                let buf = ptr::read(&me.buf);
                let len = me.len();
                buf.into_box(len).assume_init()
            }
        }
        pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> {
            if self.len() == N {
                Ok(unsafe { self.into_boxed_slice().into_array().unwrap_unchecked() })
            } else {
                Err(self)
            }
        }
        pub fn truncate(&mut self, len: usize) {
            unsafe {
                if len >= self.len {
                    return;
                }
                let remaining_len = self.len - len;
                let s = self.as_mut_ptr().add(len).cast_slice(remaining_len);
                self.len = len;
                ptr::drop_in_place(s);
            }
        }
        #[inline]
        pub const fn as_slice(&self) -> &[T] {
            unsafe {
                &*ptr::slice_from_raw_parts(self.buf.inner.ptr.as_ptr() as *const T, self.len)
            }
        }
        #[inline]
        pub const fn as_mut_slice(&mut self) -> &mut [T] {
            unsafe {
                &mut *ptr::slice_from_raw_parts_mut(self.buf.inner.ptr.as_ptr() as *mut T, self.len)
            }
        }
        #[inline]
        pub const fn as_ptr(&self) -> *const T {
            self.buf.inner.ptr.as_ptr() as *mut T
        }
        #[inline]
        pub const fn as_mut_ptr(&mut self) -> *mut T {
            self.buf.inner.ptr.as_ptr() as *mut T
        }
        #[inline]
        pub const fn as_non_null(&mut self) -> NonNull<T> {
            self.buf.non_null()
        }
        #[inline]
        pub const fn allocator(&self) -> &A {
            self.buf.allocator()
        }
        #[inline]
        pub const unsafe fn set_len(&mut self, new_len: usize) {
            self.len = new_len;
        }
        #[inline]
        pub fn swap_remove(&mut self, index: usize) -> T {
            #[cold]
            fn assert_failed(index: usize, len: usize) -> ! {
                panic!("swap_remove index (is {index}) should be < len (is {len})");
            }
            let len = self.len();
            if index >= len {
                assert_failed(index, len);
            }
            unsafe {
                let value = ptr::read(self.as_ptr().add(index));
                let base_ptr = self.as_mut_ptr();
                ptr::copy(base_ptr.add(len - 1), base_ptr.add(index), 1);
                self.set_len(len - 1);
                value
            }
        }
        pub fn insert(&mut self, index: usize, element: T) {
            let _ = self.insert_mut(index, element);
        }
        #[inline]
        pub fn insert_mut(&mut self, index: usize, element: T) -> &mut T {
            #[cold]
            fn assert_failed(index: usize, len: usize) -> ! {
                panic!("insertion index (is {index}) should be <= len (is {len})");
            }
            let len = self.len();
            if index > len {
                assert_failed(index, len);
            }
            if len == self.buf.capacity() {
                self.buf.grow_one();
            }
            unsafe {
                let p = self.as_mut_ptr().add(index);
                {
                    if index < len {
                        ptr::copy(p, p.add(1), len - index);
                    }
                    ptr::write(p, element);
                }
                self.set_len(len + 1);
                &mut *p
            }
        }
        pub fn remove(&mut self, index: usize) -> T {
            #[cold]
            fn assert_failed(index: usize, len: usize) -> ! {
                panic!("removal index (is {index}) should be < len (is {len})");
            }
            match self.try_remove(index) {
                Some(elem) => elem,
                None => assert_failed(index, self.len()),
            }
        }
        pub fn try_remove(&mut self, index: usize) -> Option<T> {
            let len = self.len();
            if index >= len {
                return None;
            }
            let ret;
            unsafe {
                {
                    let ptr = self.as_mut_ptr().add(index);
                    ret = ptr::read(ptr);
                    ptr::copy(ptr.add(1), ptr, len - index - 1);
                }
                self.set_len(len - 1);
            }
            Some(ret)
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
            let buf = self.as_mut_ptr();
            let front_len = self.len();
            unsafe { retain_raw::<true, _, _>(buf, front_len, buf, &mut self.len, f) }
        }
        pub fn retain_unstable<F>(&mut self, mut f: F)
        where
            F: FnMut(&mut T) -> bool,
        {
            let original_len = self.len();
            if original_len == 0 {
                return;
            }
            let mut read_back = original_len;
            let mut hole = loop {
                if read_back == 0 {
                    return;
                }
                let cur = unsafe { &mut *self.as_mut_ptr().add(read_back - 1) };
                if hint::unlikely(!f(cur)) {
                    break cur;
                }
                read_back -= 1;
            };
            if read_back < self.len {
                let swap = self.pop().unwrap();
                *hole = swap;
            } else {
                self.truncate(self.len - 1);
            }
            read_back -= 1;
            while read_back > 0 {
                hole = unsafe { &mut *self.as_mut_ptr().add(read_back - 1) };
                if !f(hole) {
                    if read_back < self.len {
                        let swap = self.pop().unwrap();
                        *hole = swap;
                    } else {
                        self.truncate(self.len - 1);
                    }
                }
                read_back -= 1;
            }
        }
        #[inline]
        pub fn dedup_by_key<F, K>(&mut self, mut key: F)
        where
            F: FnMut(&mut T) -> K,
            K: PartialEq,
        {
            self.dedup_by(|a, b| key(a) == key(b))
        }
        pub fn dedup_by<F>(&mut self, mut same_bucket: F)
        where
            F: FnMut(&mut T, &mut T) -> bool,
        {
            let len = self.len();
            if len <= 1 {
                return;
            }
            let mut first_duplicate_idx: usize = 1;
            let start = self.as_mut_ptr();
            while first_duplicate_idx != len {
                let found_duplicate = {
                    let prev = unsafe { start.add(first_duplicate_idx.wrapping_sub(1)) };
                    let current = unsafe { start.add(first_duplicate_idx) };
                    unsafe { same_bucket(&mut *current, &mut *prev) }
                };
                if found_duplicate {
                    break;
                }
                first_duplicate_idx += 1;
            }
            if first_duplicate_idx == len {
                return;
            }
            unsafe {
                self.dedup_tail(same_bucket, first_duplicate_idx);
            }
        }
        unsafe fn dedup_tail<F>(&mut self, mut same_bucket: F, first_duplicate: usize)
        where
            F: FnMut(&mut T, &mut T) -> bool,
        {
            struct FillGapOnDrop<'a, T, A: crate::alloc::Allocator> {
                read: usize,
                write: usize,
                vec: &'a mut Vec<T, A>,
            }
            impl<'a, T, A: crate::alloc::Allocator> Drop for FillGapOnDrop<'a, T, A> {
                fn drop(&mut self) {
                    unsafe {
                        let ptr = self.vec.as_mut_ptr();
                        let len = self.vec.len();
                        let items_left = len.wrapping_sub(self.read);
                        let dropped_ptr = ptr.add(self.write);
                        let valid_ptr = ptr.add(self.read);
                        ptr::copy(valid_ptr, dropped_ptr, items_left);
                        let dropped = self.read.wrapping_sub(self.write);
                        self.vec.set_len(len - dropped);
                    }
                }
            }
            let start = self.as_mut_ptr();
            let len = self.len();
            let mut gap =
                FillGapOnDrop { read: first_duplicate + 1, write: first_duplicate, vec: self };
            unsafe {
                ptr::drop_in_place(start.add(first_duplicate));
            }
            unsafe {
                while gap.read < len {
                    let read_ptr = start.add(gap.read);
                    let prev_ptr = start.add(gap.write.wrapping_sub(1));
                    let found_duplicate = same_bucket(&mut *read_ptr, &mut *prev_ptr);
                    if found_duplicate {
                        gap.read += 1;
                        ptr::drop_in_place(read_ptr);
                    } else {
                        let write_ptr = start.add(gap.write);
                        ptr::copy_nonoverlapping(read_ptr, write_ptr, 1);
                        gap.write += 1;
                        gap.read += 1;
                    }
                }
                gap.vec.set_len(gap.write);
                mem::forget(gap);
            }
        }
        #[inline]
        pub fn push_within_capacity(&mut self, value: T) -> Result<&mut T, T> {
            if self.len == self.buf.capacity() {
                return Err(value);
            }
            let end = unsafe { self.as_mut_ptr().add(self.len) };
            unsafe { ptr::write(end, value) };
            self.len += 1;
            Ok(unsafe { &mut *end })
        }
        #[inline]
        pub fn pop(&mut self) -> Option<T> {
            if self.len == 0 {
                None
            } else {
                self.len -= 1;
                unsafe {
                    Some(ptr::read((self.buf.inner.ptr.as_ptr() as *const T).add(self.len)))
                }
            }
        }
        pub fn pop_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
            let last = self.last_mut()?;
            if predicate(last) { self.pop() } else { None }
        }
        #[inline]
        pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T, A>>
        where
            A: AllocatorNightly,
        {
            PeekMut::new(self)
        }
        #[inline]
        pub fn append(&mut self, other: &mut Self) {
            unsafe {
                self.append_elements(other.as_slice() as _);
                other.set_len(0);
            }
        }
        #[inline]
        unsafe fn append_elements(&mut self, other: *const [T]) {
            self.reserve(other.len());
            unsafe {
                self.append_elements_unreserved(other);
            }
        }
        #[inline]
        unsafe fn try_append_elements(&mut self, other: *const [T]) -> Result<(), TryReserveError> {
            self.try_reserve(other.len())?;
            unsafe {
                self.append_elements_unreserved(other);
            }
            Ok(())
        }
        #[inline]
        unsafe fn append_elements_unreserved(&mut self, other: *const [T]) {
            let count = other.len();
            let len = self.len();
            if count > 0 {
                unsafe {
                    ptr::copy_nonoverlapping(other as *const T, self.as_mut_ptr().add(len), count)
                };
            }
            self.len += count;
        }
        pub fn drain<R>(&mut self, range: R) -> Drain<'_, T, A>
        where
            A: AllocatorNightly,
            R: RangeBounds<usize>,
        {
            let len = self.len();
            let Range { start, end } = slice::range(range, ..len);
            unsafe {
                self.set_len(start);
                let range_slice = slice::from_raw_parts(self.as_ptr().add(start), end - start);
                Drain {
                    tail_start: end,
                    tail_len: len - end,
                    iter: range_slice.iter(),
                    vec: NonNull::from(self),
                }
            }
        }
        #[inline]
        pub fn clear(&mut self) {
            let elems: *mut [T] = self.as_mut_slice();
            unsafe {
                self.len = 0;
                ptr::drop_in_place(elems);
            }
        }
        #[inline]
        pub const fn len(&self) -> usize {
            self.len
        }
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
        #[inline]
        pub fn split_off(&mut self, at: usize) -> Self
        where
            A: Clone,
        {
            #[cold]
            fn assert_failed(at: usize, len: usize) -> ! {
                panic!("`at` split index (is {at}) should be <= len (is {len})");
            }
            if at > self.len() {
                assert_failed(at, self.len());
            }
            let other_len = self.len - at;
            let mut other = Vec::with_capacity_in(other_len, self.allocator().clone());
            unsafe {
                self.set_len(at);
                other.set_len(other_len);
                ptr::copy_nonoverlapping(self.as_ptr().add(at), other.as_mut_ptr(), other.len());
            }
            other
        }
        pub fn resize_with<F>(&mut self, new_len: usize, f: F)
        where
            F: FnMut() -> T,
        {
            let len = self.len();
            if new_len > len {
                self.extend_trusted(iter::repeat_with(f).take(new_len - len));
            } else {
                self.truncate(new_len);
            }
        }
        #[inline]
        pub fn leak<'a>(self) -> &'a mut [T]
        where
            A: 'a,
        {
            let mut me = ManuallyDrop::new(self);
            unsafe { slice::from_raw_parts_mut(me.as_mut_ptr(), me.len) }
        }
        #[inline]
        pub const fn spare_capacity_mut(&mut self) -> &mut [MaybeUninit<T>] {
            unsafe {
                slice::from_raw_parts_mut(
                    self.as_mut_ptr().add(self.len) as *mut MaybeUninit<T>,
                    self.buf.capacity() - self.len,
                )
            }
        }
        #[inline]
        pub const fn split_at_spare_mut(&mut self) -> (&mut [T], &mut [MaybeUninit<T>]) {
            let (init, spare, _) = unsafe { self.split_at_spare_mut_with_len() };
            (init, spare)
        }
        const unsafe fn split_at_spare_mut_with_len(
            &mut self,
        ) -> (&mut [T], &mut [MaybeUninit<T>], &mut usize) {
            let ptr = self.as_mut_ptr();
            let spare_ptr = unsafe { ptr.add(self.len) };
            let spare_ptr = spare_ptr.cast::<MaybeUninit<T>>();
            let spare_len = self.buf.capacity() - self.len;
            unsafe {
                let initialized = slice::from_raw_parts_mut(ptr, self.len);
                let spare = slice::from_raw_parts_mut(spare_ptr, spare_len);
                (initialized, spare, &mut self.len)
            }
        }
        pub fn into_chunks<const N: usize>(mut self) -> Vec<[T; N], A> {
            const {
                assert!(N != 0, "chunk size must be greater than zero");
            }
            let (len, cap) = (self.len(), self.capacity());
            let len_remainder = len % N;
            if len_remainder != 0 {
                self.truncate(len - len_remainder);
            }
            let cap_remainder = cap % N;
            if !T::IS_ZST && cap_remainder != 0 {
                self.buf.shrink_to_fit(cap - cap_remainder);
            }
            let (ptr, _, _, alloc) = self.into_raw_parts_with_allocator();
            unsafe { Vec::from_raw_parts_in(ptr.cast(), len / N, cap / N, alloc) }
        }
    }
    impl<T: Clone> Vec<T, Global> {
        #[inline]
        pub fn repeat(elem: T, n: usize) -> Self {
            <T as SpecFromElem>::from_elem(elem, n, Global)
        }
    }
    impl<T: Clone, A: Allocator> Vec<T, A> {
        #[inline]
        pub fn repeat_in(elem: T, n: usize, alloc: A) -> Self {
            <T as SpecFromElem>::from_elem(elem, n, alloc)
        }
        pub fn resize(&mut self, new_len: usize, value: T) {
            let len = self.len();
            if new_len > len {
                self.extend_with(new_len - len, value)
            } else {
                self.truncate(new_len);
            }
        }
        pub fn extend_from_slice(&mut self, other: &[T]) {
            self.spec_extend(other.iter())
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
    }
    impl<A: Allocator> Vec<u8, A> {
        pub(crate) fn try_extend_from_slice_of_bytes(
            &mut self,
            other: &[u8],
        ) -> Result<(), TryReserveError> {
            unsafe { self.try_append_elements(other) }
        }
    }
    impl<T, A: Allocator, const N: usize> Vec<[T; N], A> {
        pub fn into_flattened(self) -> Vec<T, A> {
            let (ptr, len, cap, alloc) = self.into_raw_parts_with_allocator();
            let (new_len, new_cap) = if T::IS_ZST {
                (
                    len.checked_mul(N).expect("the product of vec len and N shouldn't overflow"),
                    usize::MAX,
                )
            } else {
                unsafe { (len.unchecked_mul(N), cap.unchecked_mul(N)) }
            };
            unsafe { Vec::<T, A>::from_raw_parts_in(ptr.cast(), new_len, new_cap, alloc) }
        }
    }
    impl<T: Clone, A: Allocator> Vec<T, A> {
        fn extend_with(&mut self, n: usize, value: T) {
            self.spec_extend_with(n, value);
        }
    }
    impl<T: PartialEq, A: Allocator> Vec<T, A> {
        #[inline]
        pub fn dedup(&mut self) {
            self.dedup_by(|a, b| a == b);
        }
    }
    pub fn from_elem_global<T: Clone>(elem: T, n: usize) -> Vec<T> {
        Vec::repeat(elem, n)
    }
    trait ExtendFromWithinSpec {
        unsafe fn spec_extend_from_within(&mut self, src: Range<usize>);
    }
    impl<T: Clone, A: Allocator> ExtendFromWithinSpec for Vec<T, A> {
        default unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
            let (this, spare, len) = unsafe { self.split_at_spare_mut_with_len() };
            let to_clone = unsafe { this.get_unchecked(src) };
            iter::zip(to_clone, spare)
                .map(|(src, dst)| dst.write(src.clone()))
                .for_each(|_| *len += 1);
        }
    }
    impl<T: TrivialClone, A: Allocator> ExtendFromWithinSpec for Vec<T, A> {
        unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
            let count = src.len();
            {
                let (init, spare) = self.split_at_spare_mut();
                let source = unsafe { init.get_unchecked(src) };
                unsafe { ptr::copy_nonoverlapping(source.as_ptr(), spare.as_mut_ptr() as _, count) };
            }
            self.len += count;
        }
    }
    impl<T, A: Allocator> ops::Deref for Vec<T, A> {
        type Target = [T];
        #[inline]
        fn deref(&self) -> &[T] {
            self.as_slice()
        }
    }
    impl<T, A: Allocator> ops::DerefMut for Vec<T, A> {
        #[inline]
        fn deref_mut(&mut self) -> &mut [T] {
            self.as_mut_slice()
        }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for Vec<T, A> {
        fn clone(&self) -> Self {
            let alloc = self.allocator().clone();
            <[T]>::to_vec_in(self, alloc)
        }
        fn clone_from(&mut self, source: &Self) {
            crate::slice_alloc::SpecCloneIntoVec::clone_into(source.as_slice(), self);
        }
    }
    impl<T: Hash, A: Allocator> Hash for Vec<T, A> {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            Hash::hash(&**self, state)
        }
    }
    impl<T, I: SliceIndex<[T]>, A: Allocator> Index<I> for Vec<T, A> {
        type Output = I::Output;
        #[inline]
        fn index(&self, index: I) -> &Self::Output {
            Index::index(&**self, index)
        }
    }
    impl<T, I: SliceIndex<[T]>, A: Allocator> IndexMut<I> for Vec<T, A> {
        #[inline]
        fn index_mut(&mut self, index: I) -> &mut Self::Output {
            IndexMut::index_mut(&mut **self, index)
        }
    }
    impl<T> FromIterator<T> for Vec<T> {
        #[inline]
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {
            <Self as SpecFromIter<T, I::IntoIter>>::from_iter(iter.into_iter())
        }
    }
    impl<T, A: Allocator> IntoIterator for Vec<T, A> {
        type Item = T;
        type IntoIter = IntoIter<T, A>;
        #[inline]
        fn into_iter(self) -> Self::IntoIter {
            let me = ManuallyDrop::new(self);
            unsafe {
                let alloc = ManuallyDrop::new(ptr::read(me.allocator()));
                let buf = me.buf.non_null();
                let begin = buf.as_ptr();
                let end = if T::IS_ZST {
                    (begin as *const u8).wrapping_add(me.len()) as *const T
                } else {
                    begin.add(me.len()) as *const T
                };
                let cap = me.buf.capacity();
                IntoIter { buf, phantom: PhantomData, cap, alloc, ptr: buf, end }
            }
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a Vec<T, A> {
        type Item = &'a T;
        type IntoIter = slice::Iter<'a, T>;
        fn into_iter(self) -> Self::IntoIter {
            self.iter()
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut Vec<T, A> {
        type Item = &'a mut T;
        type IntoIter = slice::IterMut<'a, T>;
        fn into_iter(self) -> Self::IntoIter {
            self.iter_mut()
        }
    }
    impl<T, A: Allocator> Extend<T> for Vec<T, A> {
        #[inline]
        fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
            <Self as SpecExtend<T, I::IntoIter>>::spec_extend(self, iter.into_iter())
        }
        #[inline]
        fn extend_one(&mut self, item: T) {
            self.push(item);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
        #[inline]
        unsafe fn extend_one_unchecked(&mut self, item: T) {
            unsafe {
                let len = self.len();
                ptr::write(self.as_mut_ptr().add(len), item);
                self.set_len(len + 1);
            }
        }
    }
    impl<T, A: Allocator> Vec<T, A> {
        fn extend_desugared<I: Iterator<Item = T>>(&mut self, mut iterator: I) {
            while let Some(element) = iterator.next() {
                let len = self.len();
                if len == self.capacity() {
                    let (lower, _) = iterator.size_hint();
                    self.reserve(lower.saturating_add(1));
                }
                unsafe {
                    ptr::write(self.as_mut_ptr().add(len), element);
                    self.set_len(len + 1);
                }
            }
        }
        fn extend_trusted(&mut self, iterator: impl iter::TrustedLen<Item = T>) {
            let (low, high) = iterator.size_hint();
            if let Some(additional) = high {
                self.reserve(additional);
                let ptr = self.as_mut_ptr();
                let mut local_len = SetLenOnDrop::new(&mut self.len);
                unsafe {
                    iterator.for_each(move |element| {
                        ptr::write(ptr.add(local_len.current_len()), element);
                        local_len.increment_len(1);
                    });
                }
            } else {
                panic!("capacity overflow");
            }
        }
        #[inline]
        pub fn splice<R, I>(&mut self, range: R, replace_with: I) -> Splice<'_, I::IntoIter, A>
        where
            A: AllocatorNightly,
            R: RangeBounds<usize>,
            I: IntoIterator<Item = T>,
        {
            Splice { drain: self.drain(range), replace_with: replace_with.into_iter() }
        }
        pub fn extract_if<F, R>(&mut self, range: R, filter: F) -> ExtractIf<'_, T, F, A>
        where
            A: AllocatorNightly,
            F: FnMut(&mut T) -> bool,
            R: RangeBounds<usize>,
        {
            ExtractIf::new(self, filter, range)
        }
    }
    impl<'a, T: Copy + 'a, A: Allocator> Extend<&'a T> for Vec<T, A> {
        fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
            self.spec_extend(iter.into_iter())
        }
        #[inline]
        fn extend_one(&mut self, &item: &'a T) {
            self.push(item);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
        #[inline]
        unsafe fn extend_one_unchecked(&mut self, &item: &'a T) {
            unsafe {
                let len = self.len();
                ptr::write(self.as_mut_ptr().add(len), item);
                self.set_len(len + 1);
            }
        }
    }
    impl<T, A1, A2> PartialOrd<Vec<T, A2>> for Vec<T, A1>
    where
        T: PartialOrd,
        A1: Allocator,
        A2: Allocator,
    {
        #[inline]
        fn partial_cmp(&self, other: &Vec<T, A2>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&**self, &**other)
        }
    }
    impl<T: Eq, A: Allocator> Eq for Vec<T, A> {}
    impl<T: Ord, A: Allocator> Ord for Vec<T, A> {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            Ord::cmp(&**self, &**other)
        }
    }
    impl<T, A: Allocator> Drop for Vec<T, A>
    {
        fn drop(&mut self) {
            unsafe {
                self.as_mut_ptr().cast_slice(self.len).drop_in_place()
            }
        }
    }
    impl<T> Default for Vec<T> {
        fn default() -> Vec<T> {
            Vec::new()
        }
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for Vec<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T, A: Allocator> AsRef<Vec<T, A>> for Vec<T, A> {
        fn as_ref(&self) -> &Vec<T, A> {
            self
        }
    }
    impl<T, A: Allocator> AsMut<Vec<T, A>> for Vec<T, A> {
        fn as_mut(&mut self) -> &mut Vec<T, A> {
            self
        }
    }
    impl<T, A: Allocator> AsRef<[T]> for Vec<T, A> {
        fn as_ref(&self) -> &[T] {
            self
        }
    }
    impl<T, A: Allocator> AsMut<[T]> for Vec<T, A> {
        fn as_mut(&mut self) -> &mut [T] {
            self
        }
    }
    impl<T: Clone> From<&[T]> for Vec<T> {
        fn from(s: &[T]) -> Vec<T> {
            s.to_vec()
        }
    }
    impl<T: Clone> From<&mut [T]> for Vec<T> {
        fn from(s: &mut [T]) -> Vec<T> {
            s.to_vec()
        }
    }
    impl<T: Clone, const N: usize> From<&[T; N]> for Vec<T> {
        fn from(s: &[T; N]) -> Vec<T> {
            Self::from(s.as_slice())
        }
    }
    impl<T: Clone, const N: usize> From<&mut [T; N]> for Vec<T> {
        fn from(s: &mut [T; N]) -> Vec<T> {
            Self::from(s.as_mut_slice())
        }
    }
    impl<T, const N: usize> From<[T; N]> for Vec<T> {
        fn from(s: [T; N]) -> Vec<T> {
            <[T]>::into_vec(Box::new(s))
        }
    }
    impl<'a, T> From<Cow<'a, [T]>> for Vec<T>
    where
        [T]: ToOwned<Owned = Vec<T>>,
    {
        fn from(s: Cow<'a, [T]>) -> Vec<T> {
            s.into_owned()
        }
    }
    impl<T, A: Allocator> From<Box<[T], A>> for Vec<T, A> {
        fn from(s: Box<[T], A>) -> Self {
            s.into_vec()
        }
    }
    impl<T, A: Allocator> From<Vec<T, A>> for Box<[T], A> {
        fn from(v: Vec<T, A>) -> Self {
            v.into_boxed_slice()
        }
    }
    impl From<&str> for Vec<u8> {
        fn from(s: &str) -> Vec<u8> {
            From::from(s.as_bytes())
        }
    }
    impl<T, A: Allocator, const N: usize> TryFrom<Vec<T, A>> for [T; N]
    {
        type Error = Vec<T, A>;
        fn try_from(mut vec: Vec<T, A>) -> Result<[T; N], Vec<T, A>> {
            if vec.len() != N {
                return Err(vec);
            }
            unsafe { vec.set_len(0) };
            let array = unsafe { ptr::read(vec.as_ptr() as *const [T; N]) };
            Ok(array)
        }
    }
    struct SetLenOnDrop<'a> {
        len: &'a mut usize,
        local_len: usize,
    }
    impl<'a> SetLenOnDrop<'a> {
        #[inline]
        fn new(len: &'a mut usize) -> Self {
            SetLenOnDrop { local_len: *len, len }
        }
        #[inline]
        fn increment_len(&mut self, increment: usize) {
            self.local_len += increment;
        }
        #[inline]
        fn current_len(&self) -> usize {
            self.local_len
        }
    }
    impl Drop for SetLenOnDrop<'_> {
        #[inline]
        fn drop(&mut self) {
            *self.len = self.local_len;
        }
    }
    trait SpecExtendWith<T> {
        fn spec_extend_with(&mut self, n: usize, value: T);
    }
    impl<T: Clone, A: Allocator> SpecExtendWith<T> for Vec<T, A> {
        default fn spec_extend_with(&mut self, n: usize, value: T) {
            self.reserve(n);
            let mut ptr = unsafe { self.as_mut_ptr().add(self.len()) };
            let mut local_len = SetLenOnDrop::new(&mut self.len);
            for _ in 1..n {
                unsafe { ptr::write(ptr, value.clone()) };
                ptr = unsafe { ptr.add(1) };
                local_len.increment_len(1);
            }
            if n > 0 {
                unsafe { ptr::write(ptr, value) };
                local_len.increment_len(1);
            }
        }
    }
    impl<T: TrivialClone, A: Allocator> SpecExtendWith<T> for Vec<T, A> {
        fn spec_extend_with(&mut self, n: usize, value: T) {
            if n == 0 {
                return;
            }
            self.reserve(n);
            let ptr = unsafe { self.as_mut_ptr().add(self.len()) };
            let mut i = 0;
            while i < n {
                unsafe { ptr.add(i).copy_from_nonoverlapping(&value, 1) };
                i += 1;
            }
            self.len += n;
            mem::forget(value);
        }
    }
    trait SpecExtend<T, I> {
        fn spec_extend(&mut self, iter: I);
    }
    impl<T, I, A: Allocator> SpecExtend<T, I> for Vec<T, A>
    where
        I: Iterator<Item = T>,
    {
        default fn spec_extend(&mut self, iter: I) {
            self.extend_desugared(iter)
        }
    }
    impl<T, I, A: Allocator> SpecExtend<T, I> for Vec<T, A>
    where
        I: TrustedLen<Item = T>,
    {
        default fn spec_extend(&mut self, iterator: I) {
            self.extend_trusted(iterator)
        }
    }
    impl<T, A1: Allocator, A2: Allocator> SpecExtend<T, IntoIter<T, A2>> for Vec<T, A1> {
        fn spec_extend(&mut self, iterator: IntoIter<T, A2>) {
            unsafe {
                self.append_elements(iterator.as_slice() as _);
            }
            iterator.forget_remaining_elements_and_dealloc();
        }
    }
    impl<'a, T: 'a, I, A: Allocator> SpecExtend<&'a T, I> for Vec<T, A>
    where
        I: Iterator<Item = &'a T>,
        T: Clone,
    {
        default fn spec_extend(&mut self, iterator: I) {
            <Self as SpecExtend<T, iter::Cloned<I>>>::spec_extend(self, iterator.cloned())
        }
    }
    impl<'a, T: 'a, A: Allocator> SpecExtend<&'a T, slice::Iter<'a, T>> for Vec<T, A>
    where
        T: TrivialClone,
    {
        fn spec_extend(&mut self, iterator: slice::Iter<'a, T>) {
            let slice = iterator.as_slice();
            unsafe { self.append_elements(slice) };
        }
    }
    trait SpecFromElem: Sized {
        fn from_elem<A: Allocator>(elem: Self, n: usize, alloc: A) -> Vec<Self, A>;
    }
    impl<T: Clone> SpecFromElem for T {
        default fn from_elem<A: Allocator>(elem: Self, n: usize, alloc: A) -> Vec<Self, A> {
            let mut v = Vec::with_capacity_in(n, alloc);
            v.extend_with(n, elem);
            v
        }
    }
    macro_rules! zeroed { ($($t:ty)*) => { $(impl SpecFromElem for $t {
        fn from_elem<A: Allocator>(elem: $t, n: usize, alloc: A) -> Vec<$t, A> {
            if elem == (0 as $t) { return Vec { buf: RawVec::with_capacity_zeroed_in(n, alloc), len: n }; }
            let mut v = Vec::with_capacity_in(n, alloc);
            v.extend_with(n, elem);
            v
        }
    })* } }
    zeroed! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    trait SpecFromIterNested<T, I> {
        fn from_iter(iter: I) -> Self;
    }
    impl<T, I> SpecFromIterNested<T, I> for Vec<T>
    where
        I: Iterator<Item = T>,
    {
        default fn from_iter(mut iterator: I) -> Self {
            let mut vector = match iterator.next() {
                None => return Vec::new(),
                Some(element) => {
                    let (lower, _) = iterator.size_hint();
                    let initial_capacity =
                        cmp::max(RawVec::<T>::MIN_NON_ZERO_CAP, lower.saturating_add(1));
                    let mut vector = Vec::with_capacity(initial_capacity);
                    unsafe {
                        ptr::write(vector.as_mut_ptr(), element);
                        vector.set_len(1);
                    }
                    vector
                }
            };
            <Vec<T> as SpecExtend<T, I>>::spec_extend(&mut vector, iterator);
            vector
        }
    }
    impl<T, I> SpecFromIterNested<T, I> for Vec<T>
    where
        I: TrustedLen<Item = T>,
    {
        fn from_iter(iterator: I) -> Self {
            let mut vector = match iterator.size_hint() {
                (_, Some(upper)) => Vec::with_capacity(upper),
                _ => panic!("capacity overflow"),
            };
            vector.spec_extend(iterator);
            vector
        }
    }
    trait SpecFromIter<T, I> {
        fn from_iter(iter: I) -> Self;
    }
    impl<T, I> SpecFromIter<T, I> for Vec<T>
    where
        I: Iterator<Item = T>,
    {
        default fn from_iter(iterator: I) -> Self {
            SpecFromIterNested::from_iter(iterator)
        }
    }
    impl<T> SpecFromIter<T, IntoIter<T>> for Vec<T> {
        fn from_iter(iterator: IntoIter<T>) -> Self {
            let has_advanced = iterator.buf != iterator.ptr;
            if !has_advanced || iterator.len() >= iterator.cap / 2 {
                let it = ManuallyDrop::new(iterator);
                unsafe {
                    if has_advanced {
                        ptr::copy(it.ptr.as_ptr(), it.buf.as_ptr(), it.len());
                    }
                    return Vec::from_parts(it.buf, it.len(), it.cap);
                }
            }
            let mut vec = Vec::new();
            vec.spec_extend(iterator);
            vec
        }
    }
    pub struct PeekMut<
        'a,
        T,
    A: Allocator = Global,
    > {
        vec: &'a mut Vec<T, A>,
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for PeekMut<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("PeekMut").field(self.deref()).finish()
        }
    }
    impl<'a, T, A: Allocator> PeekMut<'a, T, A> {
        fn new(vec: &'a mut Vec<T, A>) -> Option<Self> {
            if vec.is_empty() { None } else { Some(Self { vec }) }
        }
        pub fn pop(this: Self) -> T {
            unsafe { this.vec.pop().unwrap_unchecked() }
        }
    }
    impl<'a, T, A: Allocator> Deref for PeekMut<'a, T, A> {
        type Target = T;
        fn deref(&self) -> &Self::Target {
            let idx = self.vec.len() - 1;
            unsafe { self.vec.get_unchecked(idx) }
        }
    }
    impl<'a, T, A: Allocator> DerefMut for PeekMut<'a, T, A> {
        fn deref_mut(&mut self) -> &mut Self::Target {
            let idx = self.vec.len() - 1;
            unsafe { self.vec.get_unchecked_mut(idx) }
        }
    }
    pub struct ExtractIf<
        'a,
        T,
        F,
    A: Allocator = Global,
    > {
        vec: &'a mut Vec<T, A>,
        idx: usize,
        end: usize,
        del: usize,
        old_len: usize,
        pred: F,
    }
    impl<'a, T, F, A: Allocator> ExtractIf<'a, T, F, A> {
        fn new<R: RangeBounds<usize>>(vec: &'a mut Vec<T, A>, pred: F, range: R) -> Self {
            let old_len = vec.len();
            let Range { start, end } = slice::range(range, ..old_len);
            unsafe {
                vec.set_len(0);
            }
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
                let cur = unsafe { &mut *self.vec.as_mut_ptr().add(i) };
                let drained = (self.pred)(cur);
                self.idx += 1;
                if drained {
                    self.del += 1;
                    return Some(unsafe { ptr::read(cur) });
                } else if self.del > 0 {
                    unsafe {
                        let hole_slot = self.vec.as_mut_ptr().add(i - self.del);
                        ptr::copy_nonoverlapping(cur, hole_slot, 1);
                    }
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
                unsafe {
                    ptr::copy(
                        self.vec.as_ptr().add(self.idx),
                        self.vec.as_mut_ptr().add(self.idx - self.del),
                        self.old_len - self.idx,
                    );
                }
            }
            unsafe {
                self.vec.set_len(self.old_len - self.del);
            }
        }
    }
    impl<T, F, A> fmt::Debug for ExtractIf<'_, T, F, A>
    where
        T: fmt::Debug,
        A: Allocator,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let start = self.vec.as_ptr();
            let retained = unsafe { slice::from_raw_parts(start, self.idx - self.del) };
            let valid_tail =
                unsafe { slice::from_raw_parts(start.add(self.idx), self.old_len - self.idx) };
            let (remainder, skipped_tail) =
                unsafe { valid_tail.split_at_unchecked(self.end - self.idx) };
            f.debug_struct("ExtractIf")
                .field("retained", &retained)
                .field("remainder", &remainder)
                .field("skipped_tail", &skipped_tail)
                .finish_non_exhaustive()
        }
    }
    pub struct Drain<
        'a,
        T: 'a,
    A: Allocator + 'a = Global,
    > {
        tail_start: usize,
        tail_len: usize,
        iter: slice::Iter<'a, T>,
        vec: NonNull<Vec<T, A>>,
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for Drain<'_, T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Drain").field(&self.iter.as_slice()).finish()
        }
    }
    impl<'a, T, A: Allocator> Drain<'a, T, A> {
        pub fn as_slice(&self) -> &[T] {
            self.iter.as_slice()
        }
        #[inline]
        pub fn allocator(&self) -> &A {
            unsafe { self.vec.as_ref().allocator() }
        }
        pub fn keep_rest(self) {
            let mut this = ManuallyDrop::new(self);
            unsafe {
                let source_vec = this.vec.as_mut();
                let start = source_vec.len();
                let tail = this.tail_start;
                let unyielded_len = this.iter.len();
                let unyielded_ptr = this.iter.as_slice().as_ptr();
                if !T::IS_ZST {
                    let start_ptr = source_vec.as_mut_ptr().add(start);
                    if unyielded_ptr != start_ptr {
                        let src = unyielded_ptr;
                        let dst = start_ptr;
                        ptr::copy(src, dst, unyielded_len);
                    }
                    if tail != (start + unyielded_len) {
                        let src = source_vec.as_ptr().add(tail);
                        let dst = start_ptr.add(unyielded_len);
                        ptr::copy(src, dst, this.tail_len);
                    }
                }
                source_vec.set_len(start + unyielded_len + this.tail_len);
            }
        }
    }
    impl<'a, T, A: Allocator> AsRef<[T]> for Drain<'a, T, A> {
        fn as_ref(&self) -> &[T] {
            self.as_slice()
        }
    }
    unsafe impl<T: Sync, A: Sync + Allocator> Sync for Drain<'_, T, A> {}
    unsafe impl<T: Send, A: Send + Allocator> Send for Drain<'_, T, A> {}
    impl<T, A: Allocator> Iterator for Drain<'_, T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.iter.next().map(|elt| unsafe { ptr::read(elt as *const _) })
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for Drain<'_, T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back().map(|elt| unsafe { ptr::read(elt as *const _) })
        }
    }
    impl<T, A: Allocator> Drop for Drain<'_, T, A> {
        fn drop(&mut self) {
            struct DropGuard<'r, 'a, T, A: Allocator>(&'r mut Drain<'a, T, A>);
            impl<'r, 'a, T, A: Allocator> Drop for DropGuard<'r, 'a, T, A> {
                fn drop(&mut self) {
                    if self.0.tail_len > 0 {
                        unsafe {
                            let source_vec = self.0.vec.as_mut();
                            let start = source_vec.len();
                            let tail = self.0.tail_start;
                            if tail != start {
                                let src = source_vec.as_ptr().add(tail);
                                let dst = source_vec.as_mut_ptr().add(start);
                                ptr::copy(src, dst, self.0.tail_len);
                            }
                            source_vec.set_len(start + self.0.tail_len);
                        }
                    }
                }
            }
            let iter = mem::take(&mut self.iter);
            let drop_len = iter.len();
            let mut vec = self.vec;
            if T::IS_ZST {
                unsafe {
                    let vec = vec.as_mut();
                    let old_len = vec.len();
                    vec.set_len(old_len + drop_len + self.tail_len);
                    vec.truncate(old_len + self.tail_len);
                }
                return;
            }
            let _guard = DropGuard(self);
            if drop_len == 0 {
                return;
            }
            let drop_ptr = iter.as_slice().as_ptr();
            unsafe {
                let vec_ptr = vec.as_mut().as_mut_ptr();
                let drop_offset = drop_ptr.offset_from_unsigned(vec_ptr);
                let to_drop = vec_ptr.add(drop_offset).cast_slice(drop_len);
                ptr::drop_in_place(to_drop);
            }
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for Drain<'_, T, A> {
    }
    unsafe impl<T, A: Allocator> TrustedLen for Drain<'_, T, A> {}
    impl<T, A: Allocator> FusedIterator for Drain<'_, T, A> {}
    pub struct Splice<
        'a,
        I: Iterator + 'a,
    A: Allocator + 'a = Global,
    > {
        drain: Drain<'a, I::Item, A>,
        replace_with: I,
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
            self.drain.iter = [].iter();
            unsafe {
                if self.drain.tail_len == 0 {
                    self.drain.vec.as_mut().extend(self.replace_with.by_ref());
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
            let vec = unsafe { self.vec.as_mut() };
            let range_start = vec.len;
            let range_end = self.tail_start;
            for idx in range_start..range_end {
                let Some(new_item) = replace_with.next() else {
                    return false;
                };
                unsafe { vec.as_mut_ptr().add(idx).write(new_item) };
                vec.len += 1;
            }
            true
        }
        unsafe fn move_tail(&mut self, additional: usize) {
            let vec = unsafe { self.vec.as_mut() };
            let len = self.tail_start + self.tail_len;
            vec.buf.reserve(len, additional);
            let new_tail_start = self.tail_start + additional;
            unsafe {
                let src = vec.as_ptr().add(self.tail_start);
                let dst = vec.as_mut_ptr().add(new_tail_start);
                ptr::copy(src, dst, self.tail_len);
            }
            self.tail_start = new_tail_start;
        }
    }
    impl<'a, T: Clone> From<&'a [T]> for Cow<'a, [T]> {
        fn from(s: &'a [T]) -> Cow<'a, [T]> {
            Cow::Borrowed(s)
        }
    }
    impl<'a, T: Clone, const N: usize> From<&'a [T; N]> for Cow<'a, [T]> {
        fn from(s: &'a [T; N]) -> Cow<'a, [T]> {
            Cow::Borrowed(s as &[_])
        }
    }
    impl<'a, T: Clone> From<Vec<T>> for Cow<'a, [T]> {
        fn from(v: Vec<T>) -> Cow<'a, [T]> {
            Cow::Owned(v)
        }
    }
    impl<'a, T: Clone> From<&'a Vec<T>> for Cow<'a, [T]> {
        fn from(v: &'a Vec<T>) -> Cow<'a, [T]> {
            Cow::Borrowed(v.as_slice())
        }
    }
    impl<'a, T> FromIterator<T> for Cow<'a, [T]>
    where
        T: Clone,
    {
        fn from_iter<I: IntoIterator<Item = T>>(it: I) -> Cow<'a, [T]> {
            Cow::Owned(FromIterator::from_iter(it))
        }
    }
    pub struct IntoIter<
        T,
    A: Allocator = Global,
    > {
        buf: NonNull<T>,
        phantom: PhantomData<T>,
        cap: usize,
        alloc: ManuallyDrop<A>,
        ptr: NonNull<T>,
        end: *const T,
    }
    impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoIter").field(&self.as_slice()).finish()
        }
    }
    impl<T, A: Allocator> IntoIter<T, A> {
        pub fn as_slice(&self) -> &[T] {
            unsafe { slice::from_raw_parts(self.ptr.as_ptr(), self.len()) }
        }
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            unsafe { &mut *self.as_raw_mut_slice() }
        }
        #[inline]
        pub fn allocator(&self) -> &A {
            &self.alloc
        }
        fn as_raw_mut_slice(&mut self) -> *mut [T] {
            self.ptr.as_ptr().cast_slice(self.len())
        }
        fn forget_allocation_drop_remaining(&mut self) {
            let remaining = self.as_raw_mut_slice();
            self.cap = 0;
            self.buf = RawVec::new().non_null();
            self.ptr = self.buf;
            self.end = self.buf.as_ptr();
            unsafe {
                ptr::drop_in_place(remaining);
            }
        }
        pub(crate) fn forget_remaining_elements(&mut self) {
            self.end = self.ptr.as_ptr();
        }
        #[inline]
        pub(crate) fn forget_remaining_elements_and_dealloc(self) {
            let mut this = ManuallyDrop::new(self);
            unsafe {
                this.dealloc_only();
            }
        }
        #[inline]
        unsafe fn dealloc_only(&mut self) {
            let alloc = unsafe { ManuallyDrop::take(&mut self.alloc) };
            let _ = unsafe { RawVec::from_nonnull_in(self.buf, self.cap, alloc) };
        }
        #[inline]
        pub(crate) fn into_vecdeque(self) -> crate::vec_deque::VecDeque<T, A> {
            let mut this = ManuallyDrop::new(self);
            let buf = this.buf.as_ptr();
            let initialized = if T::IS_ZST || this.len() == 0 {
                0..this.len()
            } else {
                unsafe { (this.ptr.as_ptr() as *const T).offset_from_unsigned(this.buf.as_ptr())..this.end.offset_from_unsigned(buf) }
            };
            let cap = this.cap;
            let alloc = unsafe { ManuallyDrop::take(&mut this.alloc) };
            unsafe { crate::vec_deque::VecDeque::from_contiguous_raw_parts_in(buf, initialized, cap, alloc) }
        }
    }
    impl<T, A: Allocator> AsRef<[T]> for IntoIter<T, A> {
        fn as_ref(&self) -> &[T] {
            self.as_slice()
        }
    }
    unsafe impl<T: Send, A: Allocator + Send> Send for IntoIter<T, A> {}
    unsafe impl<T: Sync, A: Allocator + Sync> Sync for IntoIter<T, A> {}
    impl<T, A: Allocator> Iterator for IntoIter<T, A> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            let ptr = if T::IS_ZST {
                if self.ptr.as_ptr() == self.end as *mut T {
                    return None;
                }
                self.end = (self.end as *const u8).wrapping_sub(1) as *const T;
                self.ptr
            } else {
                if self.ptr.as_ptr() as *const T == self.end {
                    return None;
                }
                let old = self.ptr;
                self.ptr = unsafe { NonNull::new_unchecked(old.as_ptr().add(1)) };
                old
            };
            Some(unsafe { ptr::read(ptr.as_ptr()) })
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let exact = if T::IS_ZST {
                (self.end as usize).wrapping_sub(self.ptr.as_ptr() as usize)
            } else {
                unsafe { self.end.offset_from(self.ptr.as_ptr()) as usize }
            };
            (exact, Some(exact))
        }
        #[inline]
        fn count(self) -> usize {
            self.len()
        }
        #[inline]
        fn last(mut self) -> Option<T> {
            self.next_back()
        }
        #[inline]
        fn fold<B, F>(mut self, mut accum: B, mut f: F) -> B
        where
            F: FnMut(B, Self::Item) -> B,
        {
            if T::IS_ZST {
                while self.ptr.as_ptr() != self.end as *mut T {
                    let tmp = unsafe { ptr::read(self.ptr.as_ptr()) };
                    self.end = (self.end as *const u8).wrapping_sub(1) as *const T;
                    accum = f(accum, tmp);
                }
            } else {
                while self.ptr.as_ptr() as *const T != self.end {
                    let tmp = unsafe { ptr::read(self.ptr.as_ptr()) };
                    self.ptr = unsafe { NonNull::new_unchecked(self.ptr.as_ptr().add(1)) };
                    accum = f(accum, tmp);
                }
            }
            self.forget_remaining_elements_and_dealloc();
            accum
        }
    }
    impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            if T::IS_ZST {
                if self.ptr.as_ptr() == self.end as *mut _ {
                    return None;
                }
                self.end = (self.end as *const u8).wrapping_sub(1) as *const T;
                Some(unsafe { ptr::read(self.ptr.as_ptr()) })
            } else {
                if self.ptr.as_ptr() as *const T == self.end {
                    return None;
                }
                unsafe {
                    self.end = self.end.sub(1);
                    Some(ptr::read(self.end))
                }
            }
        }
    }
    impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {
    }
    impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}
    unsafe impl<T, A: Allocator> TrustedLen for IntoIter<T, A> {}
    impl<T, A> Default for IntoIter<T, A>
    where
        A: Allocator + Default,
    {
        fn default() -> Self {
            Vec::new_in(Default::default()).into_iter()
        }
    }
    impl<T: Clone, A: Allocator + Clone> Clone for IntoIter<T, A> {
        fn clone(&self) -> Self {
            self.as_slice().to_vec_in(self.alloc.deref().clone()).into_iter()
        }
    }
    impl<T, A: Allocator> Drop for IntoIter<T, A> {
        fn drop(&mut self) {
            struct DropGuard<'a, T, A: Allocator>(&'a mut IntoIter<T, A>);
            impl<T, A: Allocator> Drop for DropGuard<'_, T, A> {
                fn drop(&mut self) {
                    unsafe {
                        self.0.dealloc_only();
                    }
                }
            }
            let guard = DropGuard(self);
            unsafe {
                ptr::drop_in_place(guard.0.as_raw_mut_slice());
            }
        }
    }
    macro_rules! __impl_slice_eq1 {
        ([$($vars:tt)*] $lhs:ty, $rhs:ty $(where $ty:ty: $bound:ident)?) => {
            impl<T, U, $($vars)*> PartialEq<$rhs> for $lhs
            where
                T: PartialEq<U>,
                $($ty: $bound)?
            {
                #[inline]
                fn eq(&self, other: &$rhs) -> bool { self[..] == other[..] }
                #[inline]
                fn ne(&self, other: &$rhs) -> bool { self[..] != other[..] }
            }
        }
    }
    __impl_slice_eq1! { [A1: Allocator, A2: Allocator] Vec<T, A1>, Vec<U, A2> }
    __impl_slice_eq1! { [A: Allocator] Vec<T, A>, &[U] }
    __impl_slice_eq1! { [A: Allocator] Vec<T, A>, &mut [U] }
    __impl_slice_eq1! { [A: Allocator] &[T], Vec<U, A> }
    __impl_slice_eq1! { [A: Allocator] &mut [T], Vec<U, A> }
    __impl_slice_eq1! { [A: Allocator] Vec<T, A>, [U] }
    __impl_slice_eq1! { [A: Allocator] [T], Vec<U, A> }
    __impl_slice_eq1! { [A: Allocator] Cow<'_, [T]>, Vec<U, A> where T: Clone }
    __impl_slice_eq1! { [] Cow<'_, [T]>, &[U] where T: Clone }
    __impl_slice_eq1! { [] Cow<'_, [T]>, &mut [U] where T: Clone }
    __impl_slice_eq1! { [A: Allocator] Vec<T, A>, Cow<'_, [U]> where U: Clone }
    __impl_slice_eq1! { [] &[T], Cow<'_, [U]> where U: Clone }
    __impl_slice_eq1! { [] &mut [T], Cow<'_, [U]> where U: Clone }
    __impl_slice_eq1! { [A: Allocator, const N: usize] Vec<T, A>, [U; N] }
    __impl_slice_eq1! { [A: Allocator, const N: usize] Vec<T, A>, &[U; N] }
    /// `vec![a, b]`
    pub fn from_array<T, const N: usize>(a: [T; N]) -> Vec<T> { let mut v = Vec::with_capacity(N); unsafe { ptr::write(v.as_mut_ptr() as *mut [T; N], a); v.set_len(N); } v }
}
pub(crate) mod slice_alloc {
    use crate::{alloc::{Allocator, Global}, borrow::{Borrow, BorrowMut, ToOwned}, boxed::Box, clone::TrivialClone, cmp::Ordering::{self, Less}, iter::Extend, mem::{self, MaybeUninit}, ptr, slice::sort, vec::Vec};
    impl<T> [T] {
        #[inline]
        pub fn sort(&mut self)
        where
            T: Ord,
        {
            stable_sort(self, T::lt);
        }
        #[inline]
        pub fn sort_by<F>(&mut self, mut compare: F)
        where
            F: FnMut(&T, &T) -> Ordering,
        {
            stable_sort(self, |a, b| compare(a, b) == Less);
        }
        #[inline]
        pub fn sort_by_key<K, F>(&mut self, mut f: F)
        where
            F: FnMut(&T) -> K,
            K: Ord,
        {
            stable_sort(self, |a, b| f(a).lt(&f(b)));
        }
        #[inline]
        pub fn sort_by_cached_key<K, F>(&mut self, f: F)
        where
            F: FnMut(&T) -> K,
            K: Ord,
        {
            macro_rules! sort_by_key {
                ($t:ty, $slice:ident, $f:ident) => {{
                    let mut indices: Vec<_> =
                        $slice.iter().map($f).enumerate().map(|(i, k)| (k, i as $t)).collect();
                    indices.sort_unstable();
                    for i in 0..$slice.len() {
                        let mut index = indices[i].1;
                        while (index as usize) < i {
                            index = indices[index as usize].1;
                        }
                        indices[i].1 = index;
                        $slice.swap(i, index as usize);
                    }
                }};
            }
            let len = self.len();
            if len < 2 {
                return;
            }
            let is_using_u32_as_idx_type_helpful =
                const { size_of::<(K, u32)>() < size_of::<(K, usize)>() };
            if is_using_u32_as_idx_type_helpful && len <= (u32::MAX as usize) {
                return sort_by_key!(u32, self, f);
            }
            sort_by_key!(usize, self, f)
        }
        #[inline]
        pub fn to_vec(&self) -> Vec<T>
        where
            T: Clone,
        {
            self.to_vec_in(Global)
        }
        #[inline]
        pub fn to_vec_in<A: Allocator>(&self, alloc: A) -> Vec<T, A>
        where
            T: Clone,
        {
            return T::to_vec(self, alloc);
            trait ConvertVec {
                fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A>
                where
                    Self: Sized;
            }
            impl<T: Clone> ConvertVec for T {
                #[inline]
                default fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A> {
                    struct DropGuard<'a, T, A: Allocator> {
                        vec: &'a mut Vec<T, A>,
                        num_init: usize,
                    }
                    impl<'a, T, A: Allocator> Drop for DropGuard<'a, T, A> {
                        #[inline]
                        fn drop(&mut self) {
                            unsafe {
                                self.vec.set_len(self.num_init);
                            }
                        }
                    }
                    let mut vec = Vec::with_capacity_in(s.len(), alloc);
                    let mut guard = DropGuard { vec: &mut vec, num_init: 0 };
                    let slots = guard.vec.spare_capacity_mut();
                    for (i, b) in s.iter().enumerate() {
                        guard.num_init = i;
                        slots[i].write(b.clone());
                    }
                    crate::mem::forget(guard);
                    unsafe {
                        vec.set_len(s.len());
                    }
                    vec
                }
            }
            impl<T: TrivialClone> ConvertVec for T {
                #[inline]
                fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A> {
                    let len = s.len();
                    let mut v = Vec::with_capacity_in(len, alloc);
                    if len > 0 {
                        unsafe {
                            s.as_ptr().copy_to_nonoverlapping(v.as_mut_ptr(), len);
                            v.set_len(len);
                        }
                    }
                    v
                }
            }
        }
        #[inline]
        pub const fn into_vec<A: Allocator>(self: Box<Self, A>) -> Vec<T, A> {
            let len = self.len();
            let (b, alloc) = Box::into_raw_with_allocator(self);
            unsafe { Vec::from_raw_parts_in(b as *mut T, len, len, alloc) }
        }
        pub fn repeat(&self, n: usize) -> Vec<T>
        where
            T: Copy,
        {
            if n == 0 {
                return Vec::new();
            }
            let capacity = self.len().checked_mul(n).expect("capacity overflow");
            let mut buf = Vec::with_capacity(capacity);
            buf.extend(self);
            {
                let mut m = n >> 1;
                while m > 0 {
                    unsafe {
                        ptr::copy_nonoverlapping::<T>(
                            buf.as_ptr(),
                            (buf.as_mut_ptr()).add(buf.len()),
                            buf.len(),
                        );
                    }
                    let buf_len = buf.len();
                    unsafe { buf.set_len(buf_len * 2) };
                    m >>= 1;
                }
            }
            let rem_len = capacity - buf.len();
            if rem_len > 0 {
                unsafe {
                    ptr::copy_nonoverlapping::<T>(
                        buf.as_ptr(),
                        (buf.as_mut_ptr()).add(buf.len()),
                        rem_len,
                    );
                    buf.set_len(capacity);
                }
            }
            buf
        }
        pub fn concat<Item: ?Sized>(&self) -> <Self as Concat<Item>>::Output
        where
            Self: Concat<Item>,
        {
            Concat::concat(self)
        }
        pub fn join<Separator>(&self, sep: Separator) -> <Self as Join<Separator>>::Output
        where
            Self: Join<Separator>,
        {
            Join::join(self, sep)
        }
            pub fn connect<Separator>(&self, sep: Separator) -> <Self as Join<Separator>>::Output
        where
            Self: Join<Separator>,
        {
            Join::join(self, sep)
        }
    }
    impl [u8] {
        #[inline]
        pub fn to_ascii_uppercase(&self) -> Vec<u8> {
            self.iter().map(|b| b.to_ascii_uppercase()).collect()
        }
        #[inline]
        pub fn to_ascii_lowercase(&self) -> Vec<u8> {
            self.iter().map(|b| b.to_ascii_lowercase()).collect()
        }
    }
    pub trait Concat<Item: ?Sized> {
        type Output;
        fn concat(slice: &Self) -> Self::Output;
    }
    pub trait Join<Separator> {
        type Output;
        fn join(slice: &Self, sep: Separator) -> Self::Output;
    }
    impl<T: Clone, V: Borrow<[T]>> Concat<T> for [V] {
        type Output = Vec<T>;
        fn concat(slice: &Self) -> Vec<T> {
            let size = slice.iter().map(|slice| slice.borrow().len()).sum();
            let mut result = Vec::with_capacity(size);
            for v in slice {
                result.extend_from_slice(v.borrow())
            }
            result
        }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&T> for [V] {
        type Output = Vec<T>;
        fn join(slice: &Self, sep: &T) -> Vec<T> {
            let mut iter = slice.iter();
            let first = match iter.next() {
                Some(first) => first,
                None => return Vec::new(),
            };
            let size = slice.iter().map(|v| v.borrow().len()).sum::<usize>() + slice.len() - 1;
            let mut result = Vec::with_capacity(size);
            result.extend_from_slice(first.borrow());
            for v in iter {
                result.push(sep.clone());
                result.extend_from_slice(v.borrow())
            }
            result
        }
    }
    impl<T: Clone, V: Borrow<[T]>> Join<&[T]> for [V] {
        type Output = Vec<T>;
        fn join(slice: &Self, sep: &[T]) -> Vec<T> {
            let mut iter = slice.iter();
            let first = match iter.next() {
                Some(first) => first,
                None => return Vec::new(),
            };
            let size =
                slice.iter().map(|v| v.borrow().len()).sum::<usize>() + sep.len() * (slice.len() - 1);
            let mut result = Vec::with_capacity(size);
            result.extend_from_slice(first.borrow());
            for v in iter {
                result.extend_from_slice(sep);
                result.extend_from_slice(v.borrow())
            }
            result
        }
    }
    impl<T, A: Allocator> Borrow<[T]> for Vec<T, A> {
        fn borrow(&self) -> &[T] {
            &self[..]
        }
    }
    impl<T, A: Allocator> BorrowMut<[T]> for Vec<T, A> {
        fn borrow_mut(&mut self) -> &mut [T] {
            &mut self[..]
        }
    }
    pub(crate) trait SpecCloneIntoVec<T, A> {
        fn clone_into(&self, target: &mut Vec<T, A>) where A: Allocator;
    }
    impl<T: Clone, A: Allocator> SpecCloneIntoVec<T, A> for [T] {
        default fn clone_into(&self, target: &mut Vec<T, A>) {
            target.truncate(self.len());
            let (init, tail) = self.split_at(target.len());
            target.clone_from_slice(init);
            target.extend_from_slice(tail);
        }
    }
    impl<T: TrivialClone, A: Allocator> SpecCloneIntoVec<T, A> for [T] {
        fn clone_into(&self, target: &mut Vec<T, A>) {
            target.clear();
            target.extend_from_slice(self);
        }
    }
    impl<T: Clone> ToOwned for [T] {
        type Owned = Vec<T>;
        fn to_owned(&self) -> Vec<T> {
            self.to_vec()
        }
        fn clone_into(&self, target: &mut Vec<T>) {
            SpecCloneIntoVec::clone_into(self, target);
        }
    }
    #[inline]
    fn stable_sort<T, F>(v: &mut [T], mut is_less: F)
    where
        F: FnMut(&T, &T) -> bool,
    {
        sort::stable::sort::<T, F, Vec<T>>(v, &mut is_less);
    }
    impl<T> sort::stable::BufGuard<T> for Vec<T> {
        fn with_capacity(capacity: usize) -> Self {
            Vec::with_capacity(capacity)
        }
        fn as_uninit_slice_mut(&mut self) -> &mut [MaybeUninit<T>] {
            self.spare_capacity_mut()
        }
    }
}
mod box_convert {
    use crate::{alloc::{Allocator, StaticAllocator}, borrow::Cow, boxed::Box, pin::Pin, vec::Vec};
    impl<T> From<T> for Box<T> {
        fn from(t: T) -> Self {
            Box::new(t)
        }
    }
    impl<T: ?Sized, A: Allocator> From<Box<T, A>> for Pin<Box<T, A>>
    where
        A: StaticAllocator,
    {
        fn from(boxed: Box<T, A>) -> Self {
            Box::into_pin(boxed)
        }
    }
    impl<T: Clone> From<&[T]> for Box<[T]> {
        #[inline]
        fn from(slice: &[T]) -> Box<[T]> {
            Box::clone_from_ref(slice)
        }
    }
    impl<T: Clone> From<&mut [T]> for Box<[T]> {
        #[inline]
        fn from(slice: &mut [T]) -> Box<[T]> {
            Self::from(&*slice)
        }
    }
    impl<T: Clone> From<Cow<'_, [T]>> for Box<[T]> {
        #[inline]
        fn from(cow: Cow<'_, [T]>) -> Box<[T]> {
            match cow {
                Cow::Borrowed(slice) => Box::from(slice),
                Cow::Owned(slice) => Box::from(slice),
            }
        }
    }
    impl From<&str> for Box<str> {
        #[inline]
        fn from(s: &str) -> Box<str> {
            Box::clone_from_ref(s)
        }
    }
    impl From<&mut str> for Box<str> {
        #[inline]
        fn from(s: &mut str) -> Box<str> {
            Self::from(&*s)
        }
    }
    impl From<Cow<'_, str>> for Box<str> {
        #[inline]
        fn from(cow: Cow<'_, str>) -> Box<str> {
            match cow {
                Cow::Borrowed(s) => Box::from(s),
                Cow::Owned(s) => Box::from(s),
            }
        }
    }
    impl<A: Allocator> From<Box<str, A>> for Box<[u8], A> {
        #[inline]
        fn from(s: Box<str, A>) -> Self {
            let (raw, alloc) = Box::into_raw_with_allocator(s);
            unsafe { Box::from_raw_in(raw as *mut [u8], alloc) }
        }
    }
    impl<T, const N: usize> From<[T; N]> for Box<[T]> {
        fn from(array: [T; N]) -> Box<[T]> {
            Box::new(array)
        }
    }
    unsafe fn boxed_slice_as_array_unchecked<T, A: Allocator, const N: usize>(
        boxed_slice: Box<[T], A>,
    ) -> Box<[T; N], A> {
        debug_assert_eq!(boxed_slice.len(), N);
        unsafe { Box::cast_unchecked(boxed_slice) }
    }
    impl<T, const N: usize, A: Allocator> TryFrom<Box<[T], A>> for Box<[T; N], A> {
        type Error = Box<[T], A>;
        fn try_from(boxed_slice: Box<[T], A>) -> Result<Self, Self::Error> {
            if boxed_slice.len() == N {
                Ok(unsafe { boxed_slice_as_array_unchecked(boxed_slice) })
            } else {
                Err(boxed_slice)
            }
        }
    }
    impl<T, const N: usize, A: Allocator> TryFrom<Vec<T, A>> for Box<[T; N], A> {
        type Error = Vec<T, A>;
        fn try_from(vec: Vec<T, A>) -> Result<Self, Self::Error> {
            if vec.len() == N {
                let boxed_slice = vec.into_boxed_slice();
                Ok(unsafe { boxed_slice_as_array_unchecked(boxed_slice) })
            } else {
                Err(vec)
            }
        }
    }
}
pub(crate) mod box_iter {
    use crate::{alloc::{Allocator, Global}, borrow::Cow, boxed::Box, fmt, iter::FusedIterator, slice, string::String, vec::{self, Vec}};
    impl<I: Iterator + ?Sized, A: Allocator> Iterator for Box<I, A> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            (**self).next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (**self).size_hint()
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            (**self).nth(n)
        }
        fn last(self) -> Option<I::Item> {
            BoxIter::last(self)
        }
    }
    trait BoxIter {
        type Item;
        fn last(self) -> Option<Self::Item>;
    }
    impl<I: Iterator + ?Sized, A: Allocator> BoxIter for Box<I, A> {
        type Item = I::Item;
        default fn last(self) -> Option<I::Item> {
            #[inline]
            fn some<T>(_: Option<T>, x: T) -> Option<T> {
                Some(x)
            }
            self.fold(None, some)
        }
    }
    impl<I: Iterator, A: Allocator> BoxIter for Box<I, A> {
        fn last(self) -> Option<I::Item> {
            (*self).last()
        }
    }
    impl<I: DoubleEndedIterator + ?Sized, A: Allocator> DoubleEndedIterator for Box<I, A> {
        fn next_back(&mut self) -> Option<I::Item> {
            (**self).next_back()
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            (**self).nth_back(n)
        }
    }
    impl<I: ExactSizeIterator + ?Sized, A: Allocator> ExactSizeIterator for Box<I, A> {
        fn len(&self) -> usize {
            (**self).len()
        }
    }
    impl<I: FusedIterator + ?Sized, A: Allocator> FusedIterator for Box<I, A> {}
    impl<T, A: Allocator> IntoIterator for Box<[T], A> {
        type IntoIter = vec::IntoIter<T, A>;
        type Item = T;
        fn into_iter(self) -> vec::IntoIter<T, A> {
            self.into_vec().into_iter()
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a Box<[T], A> {
        type IntoIter = slice::Iter<'a, T>;
        type Item = &'a T;
        fn into_iter(self) -> slice::Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, A: Allocator> IntoIterator for &'a mut Box<[T], A> {
        type IntoIter = slice::IterMut<'a, T>;
        type Item = &'a mut T;
        fn into_iter(self) -> slice::IterMut<'a, T> {
            self.iter_mut()
        }
    }
    impl<T> FromIterator<T> for Box<[T]> {
        fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
            iter.into_iter().collect::<Vec<_>>().into_boxed_slice()
        }
    }
    impl FromIterator<char> for Box<str> {
        fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl<'a> FromIterator<&'a char> for Box<str> {
        fn from_iter<I: IntoIterator<Item = &'a char>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl<'a> FromIterator<&'a str> for Box<str> {
        fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl FromIterator<String> for Box<str> {
        fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl<A: Allocator> FromIterator<Box<str, A>> for Box<str> {
        fn from_iter<I: IntoIterator<Item = Box<str, A>>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl<'a> FromIterator<Cow<'a, str>> for Box<str> {
        fn from_iter<I: IntoIterator<Item = Cow<'a, str>>>(iter: I) -> Self {
            String::from_iter(iter).into_boxed_str()
        }
    }
    impl<'a, T, const N: usize, A: Allocator> IntoIterator for &'a Box<[T; N], A> {
        type IntoIter = slice::Iter<'a, T>;
        type Item = &'a T;
        fn into_iter(self) -> slice::Iter<'a, T> {
            self.iter()
        }
    }
    impl<'a, T, const N: usize, A: Allocator> IntoIterator for &'a mut Box<[T; N], A> {
        type IntoIter = slice::IterMut<'a, T>;
        type Item = &'a mut T;
        fn into_iter(self) -> slice::IterMut<'a, T> {
            self.iter_mut()
        }
    }
    pub struct BoxedArrayIntoIter<T, const N: usize, A: Allocator = Global> {
        inner: vec::IntoIter<T, A>,
    }
    impl<T, const N: usize, A: Allocator> BoxedArrayIntoIter<T, N, A> {
        pub fn as_slice(&self) -> &[T] {
            self.inner.as_slice()
        }
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            self.inner.as_mut_slice()
        }
    }
    impl<T, const N: usize, A: Allocator> Iterator for BoxedArrayIntoIter<T, N, A> {
        type Item = T;
        fn next(&mut self) -> Option<Self::Item> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let len = self.len();
            (len, Some(len))
        }
        #[inline]
        fn fold<Acc, Fold>(self, init: Acc, fold: Fold) -> Acc
        where
            Fold: FnMut(Acc, Self::Item) -> Acc,
        {
            self.inner.fold(init, fold)
        }
        fn count(self) -> usize {
            self.len()
        }
        fn last(mut self) -> Option<Self::Item> {
            self.next_back()
        }
    }
    impl<T, const N: usize, A: Allocator> DoubleEndedIterator for BoxedArrayIntoIter<T, N, A> {
        fn next_back(&mut self) -> Option<Self::Item> {
            self.inner.next_back()
        }
        #[inline]
        fn rfold<Acc, Fold>(self, init: Acc, rfold: Fold) -> Acc
        where
            Fold: FnMut(Acc, Self::Item) -> Acc,
        {
            self.inner.rfold(init, rfold)
        }
    }
    impl<T, const N: usize, A: Allocator> ExactSizeIterator for BoxedArrayIntoIter<T, N, A> {
        fn len(&self) -> usize {
            self.inner.len()
        }
    }
    impl<T, const N: usize, A: Allocator> FusedIterator for BoxedArrayIntoIter<T, N, A> {}
    impl<T: Clone, const N: usize, A: Clone + Allocator> Clone for BoxedArrayIntoIter<T, N, A> {
        fn clone(&self) -> Self {
            Self { inner: self.inner.clone() }
        }
    }
    impl<T: fmt::Debug, const N: usize, A: Allocator> fmt::Debug for BoxedArrayIntoIter<T, N, A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("BoxedArrayIntoIter").field(&self.as_slice()).finish()
        }
    }
    impl<T, const N: usize, A: Allocator> IntoIterator for Box<[T; N], A> {
        type IntoIter = BoxedArrayIntoIter<T, N, A>;
        type Item = T;
        fn into_iter(self) -> BoxedArrayIntoIter<T, N, A> {
            BoxedArrayIntoIter { inner: (self as Box<[T], A>).into_vec().into_iter() }
        }
    }
}
pub mod string {
    use crate::{alloc::Allocator, ascii, borrow::{Cow, ToOwned}, boxed::Box, collections::TryReserveError, fmt, hash, iter::{from_fn, FusedIterator}, mem::MaybeUninit, ops::{self, Add, AddAssign, Range, RangeBounds}, ptr, slice, str::{self, from_utf8_unchecked_mut, pattern::{Pattern, Utf8Pattern}, CharIndices, Chars, FromStr, Utf8Error}, str_alloc::from_boxed_utf8_unchecked, vec::{self, Vec}};

    #[derive(PartialEq, PartialOrd, Eq, Ord)]
    #[lang = "String"]
    pub struct String {
        vec: Vec<u8>,
    }
    #[derive(Debug, PartialEq, Eq)]
    pub struct FromUtf8Error {
        bytes: Vec<u8>,
        error: Utf8Error,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct FromUtf16Error {
        kind: FromUtf16ErrorKind,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    enum FromUtf16ErrorKind {
        LoneSurrogate,
        OddBytes,
    }
    impl String {
        #[inline]
        pub const fn new() -> String {
            String { vec: Vec::new() }
        }
        #[inline]
        pub fn with_capacity(capacity: usize) -> String {
            String { vec: Vec::with_capacity(capacity) }
        }
        #[inline]
        pub fn try_with_capacity(capacity: usize) -> Result<String, TryReserveError> {
            Ok(String { vec: Vec::try_with_capacity(capacity)? })
        }
        #[inline]
        pub fn from_utf8(vec: Vec<u8>) -> Result<String, FromUtf8Error> {
            match str::from_utf8(&vec) {
                Ok(..) => Ok(String { vec }),
                Err(e) => Err(FromUtf8Error { bytes: vec, error: e }),
            }
        }
        pub fn from_utf8_lossy(v: &[u8]) -> Cow<'_, str> {
            let mut iter = v.utf8_chunks();
            let Some(chunk) = iter.next() else {
                return Cow::Borrowed("");
            };
            let first_valid = chunk.valid();
            if chunk.invalid().is_empty() {
                debug_assert_eq!(first_valid.len(), v.len());
                return Cow::Borrowed(first_valid);
            }
            const REPLACEMENT: &str = "\u{FFFD}";
            let mut res = String::with_capacity(v.len());
            res.push_str(first_valid);
            res.push_str(REPLACEMENT);
            for chunk in iter {
                res.push_str(chunk.valid());
                if !chunk.invalid().is_empty() {
                    res.push_str(REPLACEMENT);
                }
            }
            Cow::Owned(res)
        }
        pub fn from_utf8_lossy_owned(v: Vec<u8>) -> String {
            if let Cow::Owned(string) = String::from_utf8_lossy(&v) {
                string
            } else {
                unsafe { String::from_utf8_unchecked(v) }
            }
        }
        pub fn from_utf16(v: &[u16]) -> Result<String, FromUtf16Error> {
            Self::from_utf16_units(v.iter().cloned(), v.len())
        }
        #[inline]
        fn from_utf16_units(
            units: impl Iterator<Item = u16>,
            capacity: usize,
        ) -> Result<String, FromUtf16Error> {
            let mut ret = String::with_capacity(capacity);
            for c in char::decode_utf16(units) {
                let Ok(c) = c else {
                    return Err(FromUtf16Error { kind: FromUtf16ErrorKind::LoneSurrogate });
                };
                ret.push(c);
            }
            Ok(ret)
        }
        #[inline]
        pub fn from_utf16_lossy(v: &[u16]) -> String {
            Self::from_utf16_lossy_units(v.iter().copied(), v.len())
        }
        #[inline]
        fn from_utf16_lossy_units(units: impl Iterator<Item = u16>, capacity: usize) -> String {
            let mut ret = String::with_capacity(capacity);
            for c in char::decode_utf16(units) {
                ret.push(c.unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            ret
        }
        pub fn from_utf16le(v: &[u8]) -> Result<String, FromUtf16Error> {
            let (chunks, []) = v.as_chunks::<2>() else {
                return Err(FromUtf16Error { kind: FromUtf16ErrorKind::OddBytes });
            };
            match (cfg!(target_endian = "little"), unsafe { v.align_to::<u16>() }) {
                (true, ([], v, [])) => Self::from_utf16(v),
                _ => {
                    Self::from_utf16_units(chunks.iter().copied().map(u16::from_le_bytes), chunks.len())
                }
            }
        }
        pub fn from_utf16le_lossy(v: &[u8]) -> String {
            match (cfg!(target_endian = "little"), unsafe { v.align_to::<u16>() }) {
                (true, ([], v, [])) => Self::from_utf16_lossy(v),
                (true, ([], v, [_remainder])) => Self::from_utf16_lossy(v) + "\u{FFFD}",
                _ => {
                    let (chunks, remainder) = v.as_chunks::<2>();
                    let string = Self::from_utf16_lossy_units(
                        chunks.iter().copied().map(u16::from_le_bytes),
                        chunks.len(),
                    );
                    if remainder.is_empty() { string } else { string + "\u{FFFD}" }
                }
            }
        }
        pub fn from_utf16be(v: &[u8]) -> Result<String, FromUtf16Error> {
            let (chunks, []) = v.as_chunks::<2>() else {
                return Err(FromUtf16Error { kind: FromUtf16ErrorKind::OddBytes });
            };
            match (cfg!(target_endian = "big"), unsafe { v.align_to::<u16>() }) {
                (true, ([], v, [])) => Self::from_utf16(v),
                _ => {
                    Self::from_utf16_units(chunks.iter().copied().map(u16::from_be_bytes), chunks.len())
                }
            }
        }
        pub fn from_utf16be_lossy(v: &[u8]) -> String {
            match (cfg!(target_endian = "big"), unsafe { v.align_to::<u16>() }) {
                (true, ([], v, [])) => Self::from_utf16_lossy(v),
                (true, ([], v, [_remainder])) => Self::from_utf16_lossy(v) + "\u{FFFD}",
                _ => {
                    let (chunks, remainder) = v.as_chunks::<2>();
                    let string = Self::from_utf16_lossy_units(
                        chunks.iter().copied().map(u16::from_be_bytes),
                        chunks.len(),
                    );
                    if remainder.is_empty() { string } else { string + "\u{FFFD}" }
                }
            }
        }
        #[inline]
        pub fn into_raw_parts(self) -> (*mut u8, usize, usize) {
            self.vec.into_raw_parts()
        }
        #[inline]
        pub unsafe fn from_raw_parts(buf: *mut u8, length: usize, capacity: usize) -> String {
            unsafe { String { vec: Vec::from_raw_parts(buf, length, capacity) } }
        }
        #[inline]
        pub unsafe fn from_utf8_unchecked(bytes: Vec<u8>) -> String {
            String { vec: bytes }
        }
        #[inline]
        pub const fn into_bytes(self) -> Vec<u8> {
            self.vec
        }
        #[inline]
        pub const fn as_str(&self) -> &str {
            unsafe { str::from_utf8_unchecked(self.vec.as_slice()) }
        }
        #[inline]
        pub const fn as_mut_str(&mut self) -> &mut str {
            unsafe { str::from_utf8_unchecked_mut(self.vec.as_mut_slice()) }
        }
        #[inline]
        pub fn push_str(&mut self, string: &str) {
            self.vec.extend_from_slice(string.as_bytes())
        }
        pub(crate) fn try_push_str(&mut self, string: &str) -> Result<(), TryReserveError> {
            self.vec.try_extend_from_slice_of_bytes(string.as_bytes())
        }
        #[inline]
        fn push_str_slice(&mut self, slice: &[&str]) {
            let additional = slice.iter().fold(0usize, |n, x| n.saturating_add(x.len()));
            self.reserve(additional);
            let (ptr, len, cap) = crate::mem::take(self).into_raw_parts();
            unsafe {
                let mut dst = ptr.add(len);
                for new in slice {
                    crate::ptr::copy_nonoverlapping(new.as_ptr(), dst, new.len());
                    dst = dst.add(new.len());
                }
                *self = String::from_raw_parts(ptr, len + additional, cap);
            }
        }
        pub fn extend_from_within<R>(&mut self, src: R)
        where
            R: RangeBounds<usize>,
        {
            let src @ Range { start, end } = slice::range(src, ..self.len());
            assert!(self.is_char_boundary(start));
            assert!(self.is_char_boundary(end));
            self.vec.extend_from_within(src);
        }
        #[inline]
        pub const fn capacity(&self) -> usize {
            self.vec.capacity()
        }
        #[inline]
        pub fn reserve(&mut self, additional: usize) {
            self.vec.reserve(additional)
        }
        #[inline]
        pub fn reserve_exact(&mut self, additional: usize) {
            self.vec.reserve_exact(additional)
        }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.vec.try_reserve(additional)
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.vec.try_reserve_exact(additional)
        }
        #[inline]
        pub fn shrink_to_fit(&mut self) {
            self.vec.shrink_to_fit()
        }
        #[inline]
        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.vec.shrink_to(min_capacity)
        }
        #[inline]
        pub fn push(&mut self, ch: char) {
            let len = self.len();
            let ch_len = ch.len_utf8();
            self.reserve(ch_len);
            unsafe {
                crate::char::encode_utf8_raw_unchecked(ch as u32, self.vec.as_mut_ptr().add(len));
                self.vec.set_len(len + ch_len);
            }
        }
        #[inline]
        pub const fn as_bytes(&self) -> &[u8] {
            self.vec.as_slice()
        }
        #[inline]
        pub fn truncate(&mut self, new_len: usize) {
            if new_len >= self.len() {
                return;
            }
            assert!(self.is_char_boundary(new_len));
            self.vec.truncate(new_len)
        }
        #[inline]
        pub fn pop(&mut self) -> Option<char> {
            let ch = self.chars().rev().next()?;
            let newlen = self.len() - ch.len_utf8();
            unsafe {
                self.vec.set_len(newlen);
            }
            Some(ch)
        }
        #[inline]
        pub fn remove(&mut self, idx: usize) -> char {
            let ch = match self[idx..].chars().next() {
                Some(ch) => ch,
                None => panic!("cannot remove a char from the end of a string"),
            };
            let next = idx + ch.len_utf8();
            let len = self.len();
            unsafe {
                ptr::copy(self.vec.as_ptr().add(next), self.vec.as_mut_ptr().add(idx), len - next);
                self.vec.set_len(len - (next - idx));
            }
            ch
        }
        pub fn remove_matches<P: Pattern>(&mut self, pat: P) {
            use crate::str::pattern::Searcher;
            let rejections = {
                let mut searcher = pat.into_searcher(self);
                let mut front = 0;
                let rejections: Vec<_> = from_fn(|| {
                    let (start, end) = searcher.next_match()?;
                    let prev_front = front;
                    front = end;
                    Some((prev_front, start))
                })
                .collect();
                rejections.into_iter().chain(Some((front, self.len())))
            };
            let mut len = 0;
            let ptr = self.vec.as_mut_ptr();
            for (start, end) in rejections {
                let count = end - start;
                if start != len {
                    unsafe {
                        ptr::copy(ptr.add(start), ptr.add(len), count);
                    }
                }
                len += count;
            }
            unsafe {
                self.vec.set_len(len);
            }
        }
        #[inline]
        pub fn retain<F>(&mut self, mut f: F)
        where
            F: FnMut(char) -> bool,
        {
            struct SetLenOnDrop<'a> {
                s: &'a mut String,
                idx: usize,
                del_bytes: usize,
            }
            impl<'a> Drop for SetLenOnDrop<'a> {
                fn drop(&mut self) {
                    let new_len = self.idx - self.del_bytes;
                    debug_assert!(new_len <= self.s.len());
                    unsafe { self.s.vec.set_len(new_len) };
                }
            }
            let len = self.len();
            let mut guard = SetLenOnDrop { s: self, idx: 0, del_bytes: 0 };
            while guard.idx < len {
                let ch =
                    unsafe { guard.s.get_unchecked(guard.idx..len).chars().next().unwrap_unchecked() };
                let ch_len = ch.len_utf8();
                if !f(ch) {
                    guard.del_bytes += ch_len;
                } else if guard.del_bytes > 0 {
                    ch.encode_utf8(unsafe {
                        crate::slice::from_raw_parts_mut(
                            guard.s.as_mut_ptr().add(guard.idx - guard.del_bytes),
                            ch.len_utf8(),
                        )
                    });
                }
                guard.idx += ch_len;
            }
            drop(guard);
        }
        #[inline]
        pub fn insert(&mut self, idx: usize, ch: char) {
            assert!(self.is_char_boundary(idx));
            let len = self.len();
            let ch_len = ch.len_utf8();
            self.reserve(ch_len);
            unsafe {
                ptr::copy(
                    self.vec.as_ptr().add(idx),
                    self.vec.as_mut_ptr().add(idx + ch_len),
                    len - idx,
                );
            }
            unsafe {
                crate::char::encode_utf8_raw_unchecked(ch as u32, self.vec.as_mut_ptr().add(idx));
            }
            unsafe {
                self.vec.set_len(len + ch_len);
            }
        }
        #[inline]
        pub fn insert_str(&mut self, idx: usize, string: &str) {
            assert!(self.is_char_boundary(idx));
            let len = self.len();
            let amt = string.len();
            self.reserve(amt);
            unsafe {
                ptr::copy(self.vec.as_ptr().add(idx), self.vec.as_mut_ptr().add(idx + amt), len - idx);
            }
            unsafe {
                ptr::copy_nonoverlapping(string.as_ptr(), self.vec.as_mut_ptr().add(idx), amt);
            }
            unsafe {
                self.vec.set_len(len + amt);
            }
        }
        #[inline]
        pub const unsafe fn as_mut_vec(&mut self) -> &mut Vec<u8> {
            &mut self.vec
        }
        #[inline]
        #[lint::no_implicit_autorefs]
        pub const fn len(&self) -> usize {
            self.vec.len()
        }
        #[inline]
        #[lint::no_implicit_autorefs]
        pub const fn is_empty(&self) -> bool {
            self.len() == 0
        }
        #[inline]
        pub fn split_off(&mut self, at: usize) -> String {
            assert!(self.is_char_boundary(at));
            let other = self.vec.split_off(at);
            unsafe { String::from_utf8_unchecked(other) }
        }
        #[inline]
        pub fn clear(&mut self) {
            self.vec.clear()
        }
        pub fn drain<R>(&mut self, range: R) -> Drain<'_>
        where
            R: RangeBounds<usize>,
        {
            let Range { start, end } = slice::range(range, ..self.len());
            assert!(self.is_char_boundary(start));
            assert!(self.is_char_boundary(end));
            let self_ptr = self as *mut _;
            let chars_iter = unsafe { self.get_unchecked(start..end) }.chars();
            Drain { start, end, iter: chars_iter, string: self_ptr }
        }
        #[inline]
        pub fn into_chars(self) -> IntoChars {
            IntoChars { bytes: self.into_bytes().into_iter() }
        }
        pub fn replace_range<R>(&mut self, range: R, replace_with: &str)
        where
            R: RangeBounds<usize>,
        {
            let checked_range = slice::range(range, ..self.len());
            assert!(
                self.is_char_boundary(checked_range.start),
                "start of range should be a character boundary"
            );
            assert!(
                self.is_char_boundary(checked_range.end),
                "end of range should be a character boundary"
            );
            if replace_with.len() > checked_range.len() {
                self.reserve(replace_with.len() - checked_range.len());
            }
            unsafe { self.as_mut_vec() }.splice(checked_range, replace_with.bytes());
        }
        pub fn replace_first<P: Pattern>(&mut self, from: P, to: &str) {
            let range = match self.match_indices(from).next() {
                Some((start, match_str)) => start..start + match_str.len(),
                None => return,
            };
            self.replace_range(range, to);
        }
        pub fn replace_last<P: Pattern>(&mut self, from: P, to: &str)
        where
            for<'a> P::Searcher<'a>: crate::str::pattern::ReverseSearcher<'a>,
        {
            let range = match self.rmatch_indices(from).next() {
                Some((start, match_str)) => start..start + match_str.len(),
                None => return,
            };
            self.replace_range(range, to);
        }
        #[inline]
        pub fn into_boxed_str(self) -> Box<str> {
            let slice = self.vec.into_boxed_slice();
            unsafe { from_boxed_utf8_unchecked(slice) }
        }
        #[inline]
        pub fn leak<'a>(self) -> &'a mut str {
            let slice = self.vec.leak();
            unsafe { from_utf8_unchecked_mut(slice) }
        }
    }
    impl FromUtf8Error {
        pub fn as_bytes(&self) -> &[u8] {
            &self.bytes[..]
        }
        pub fn into_utf8_lossy(self) -> String {
            const REPLACEMENT: &str = "\u{FFFD}";
            let mut res = {
                let mut v = Vec::with_capacity(self.bytes.len());
                v.extend_from_slice(&self.bytes[..self.error.valid_up_to()]);
                unsafe { String::from_utf8_unchecked(v) }
            };
            let iter = self.bytes[self.error.valid_up_to()..].utf8_chunks();
            for chunk in iter {
                res.push_str(chunk.valid());
                if !chunk.invalid().is_empty() {
                    res.push_str(REPLACEMENT);
                }
            }
            res
        }
        pub fn into_bytes(self) -> Vec<u8> {
            self.bytes
        }
        pub fn utf8_error(&self) -> Utf8Error {
            self.error
        }
    }
    impl fmt::Display for FromUtf8Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&self.error, f)
        }
    }
    impl fmt::Display for FromUtf16Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self.kind {
                FromUtf16ErrorKind::LoneSurrogate => "invalid utf-16: lone surrogate found",
                FromUtf16ErrorKind::OddBytes => "invalid utf-16: odd number of bytes",
            }
            .fmt(f)
        }
    }
    impl Clone for String {
        fn clone(&self) -> Self {
            String { vec: self.vec.clone() }
        }
        fn clone_from(&mut self, source: &Self) {
            self.vec.clone_from(&source.vec);
        }
    }
    impl FromIterator<char> for String {
        fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String {
            FromCharIterSpec::to_string_spec(iter.into_iter())
        }
    }
    trait FromCharIterSpec: Iterator<Item = char> {
        fn to_string_spec(self) -> String;
    }
    impl<T> FromCharIterSpec for T
    where
        T: Iterator<Item = char>,
    {
        default fn to_string_spec(self) -> String {
            let mut buf = String::new();
            buf.extend(self);
            buf
        }
    }
    impl<'a> FromIterator<&'a char> for String {
        fn from_iter<I: IntoIterator<Item = &'a char>>(iter: I) -> String {
            let mut buf = String::new();
            buf.extend(iter);
            buf
        }
    }
    impl<'a> FromIterator<&'a str> for String {
        fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> String {
            let mut buf = String::new();
            buf.extend(iter);
            buf
        }
    }
    impl FromIterator<String> for String {
        fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> String {
            let mut iterator = iter.into_iter();
            match iterator.next() {
                None => String::new(),
                Some(mut buf) => {
                    buf.extend(iterator);
                    buf
                }
            }
        }
    }
    impl<A: Allocator> FromIterator<Box<str, A>> for String {
        fn from_iter<I: IntoIterator<Item = Box<str, A>>>(iter: I) -> String {
            let mut buf = String::new();
            buf.extend(iter);
            buf
        }
    }
    impl<'a> FromIterator<Cow<'a, str>> for String {
        fn from_iter<I: IntoIterator<Item = Cow<'a, str>>>(iter: I) -> String {
            let mut iterator = iter.into_iter();
            match iterator.next() {
                None => String::new(),
                Some(cow) => {
                    let mut buf = cow.into_owned();
                    buf.extend(iterator);
                    buf
                }
            }
        }
    }
    impl FromIterator<crate::ascii::Char> for String {
        fn from_iter<I: IntoIterator<Item = crate::ascii::Char>>(iter: I) -> Self {
            let buf = iter.into_iter().map(crate::ascii::Char::to_u8).collect();
            unsafe { String::from_utf8_unchecked(buf) }
        }
    }
    impl<'a> FromIterator<&'a crate::ascii::Char> for String {
        fn from_iter<I: IntoIterator<Item = &'a crate::ascii::Char>>(iter: I) -> Self {
            let buf = iter.into_iter().copied().map(crate::ascii::Char::to_u8).collect();
            unsafe { String::from_utf8_unchecked(buf) }
        }
    }
    impl Extend<char> for String {
        fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
            SpecExtendChars::spec_extend_into(iter, self);
        }
        #[inline]
        fn extend_one(&mut self, c: char) {
            self.push(c);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
    }
    trait SpecExtendChars {
        fn spec_extend_into(self, s: &mut String);
    }
    impl<T: IntoIterator<Item = char>> SpecExtendChars for T {
        default fn spec_extend_into(self, target: &mut String) {
            let iterator = self.into_iter();
            let (lower_bound, _) = iterator.size_hint();
            target.reserve(lower_bound);
            iterator.for_each(move |c| target.push(c));
        }
    }
    impl<'a> Extend<&'a char> for String {
        fn extend<I: IntoIterator<Item = &'a char>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
        #[inline]
        fn extend_one(&mut self, &c: &'a char) {
            self.push(c);
        }
        #[inline]
        fn extend_reserve(&mut self, additional: usize) {
            self.reserve(additional);
        }
    }
    impl<'a> Extend<&'a str> for String {
        fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
            <I as SpecExtendStr>::spec_extend_into(iter, self)
        }
        #[inline]
        fn extend_one(&mut self, s: &'a str) {
            self.push_str(s);
        }
    }
    trait SpecExtendStr {
        fn spec_extend_into(self, s: &mut String);
    }
    impl<'a, T: IntoIterator<Item = &'a str>> SpecExtendStr for T {
        default fn spec_extend_into(self, target: &mut String) {
            self.into_iter().for_each(move |s| target.push_str(s));
        }
    }
    impl<const N: usize> SpecExtendStr for [&str; N] {
        fn spec_extend_into(self, target: &mut String) {
            target.push_str_slice(&self[..]);
        }
    }
    impl<A: Allocator> Extend<Box<str, A>> for String {
        fn extend<I: IntoIterator<Item = Box<str, A>>>(&mut self, iter: I) {
            iter.into_iter().for_each(move |s| self.push_str(&s));
        }
    }
    impl Extend<String> for String {
        fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
            iter.into_iter().for_each(move |s| self.push_str(&s));
        }
        #[inline]
        fn extend_one(&mut self, s: String) {
            self.push_str(&s);
        }
    }
    impl<'a> Extend<Cow<'a, str>> for String {
        fn extend<I: IntoIterator<Item = Cow<'a, str>>>(&mut self, iter: I) {
            iter.into_iter().for_each(move |s| self.push_str(&s));
        }
        #[inline]
        fn extend_one(&mut self, s: Cow<'a, str>) {
            self.push_str(&s);
        }
    }
    impl Extend<crate::ascii::Char> for String {
        #[inline]
        fn extend<I: IntoIterator<Item = crate::ascii::Char>>(&mut self, iter: I) {
            self.vec.extend(iter.into_iter().map(|c| c.to_u8()));
        }
        #[inline]
        fn extend_one(&mut self, c: crate::ascii::Char) {
            self.vec.push(c.to_u8());
        }
    }
    impl<'a> Extend<&'a crate::ascii::Char> for String {
        #[inline]
        fn extend<I: IntoIterator<Item = &'a crate::ascii::Char>>(&mut self, iter: I) {
            self.extend(iter.into_iter().cloned());
        }
        #[inline]
        fn extend_one(&mut self, c: &'a crate::ascii::Char) {
            self.vec.push(c.to_u8());
        }
    }
    unsafe impl<'b> Pattern for &'b String {
        type Searcher<'a> = <&'b str as Pattern>::Searcher<'a>;
        fn into_searcher(self, haystack: &str) -> <&'b str as Pattern>::Searcher<'_> {
            self[..].into_searcher(haystack)
        }
        #[inline]
        fn is_contained_in(self, haystack: &str) -> bool {
            self[..].is_contained_in(haystack)
        }
        #[inline]
        fn is_prefix_of(self, haystack: &str) -> bool {
            self[..].is_prefix_of(haystack)
        }
        #[inline]
        fn strip_prefix_of(self, haystack: &str) -> Option<&str> {
            self[..].strip_prefix_of(haystack)
        }
        #[inline]
        fn is_suffix_of<'a>(self, haystack: &'a str) -> bool
        where
            Self::Searcher<'a>: crate::str::pattern::ReverseSearcher<'a>,
        {
            self[..].is_suffix_of(haystack)
        }
        #[inline]
        fn strip_suffix_of<'a>(self, haystack: &'a str) -> Option<&'a str>
        where
            Self::Searcher<'a>: crate::str::pattern::ReverseSearcher<'a>,
        {
            self[..].strip_suffix_of(haystack)
        }
        #[inline]
        fn as_utf8_pattern(&self) -> Option<Utf8Pattern<'_>> {
            Some(Utf8Pattern::StringPattern(self.as_str()))
        }
    }
    macro_rules! impl_eq {
        ($lhs:ty, $rhs: ty) => {
            impl PartialEq<$rhs> for $lhs {
                #[inline]
                fn eq(&self, other: &$rhs) -> bool {
                    PartialEq::eq(&self[..], &other[..])
                }
                #[inline]
                fn ne(&self, other: &$rhs) -> bool {
                    PartialEq::ne(&self[..], &other[..])
                }
            }
            impl PartialEq<$lhs> for $rhs {
                #[inline]
                fn eq(&self, other: &$lhs) -> bool {
                    PartialEq::eq(&self[..], &other[..])
                }
                #[inline]
                fn ne(&self, other: &$lhs) -> bool {
                    PartialEq::ne(&self[..], &other[..])
                }
            }
        };
    }
    impl_eq! { String, str }
    impl_eq! { String, &str }
    impl_eq! { Cow<'_, str>, str }
    impl_eq! { Cow<'_, str>, &'_ str }
    impl_eq! { Cow<'_, str>, String }
    impl Default for String {
        #[inline]
        fn default() -> String {
            String::new()
        }
    }
    impl fmt::Display for String {
        #[inline]
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&**self, f)
        }
    }
    impl fmt::Debug for String {
        #[inline]
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(&**self, f)
        }
    }
    impl hash::Hash for String {
        #[inline]
        fn hash<H: hash::Hasher>(&self, hasher: &mut H) {
            (**self).hash(hasher)
        }
    }
    impl Add<&str> for String {
        type Output = String;
        #[inline]
        fn add(mut self, other: &str) -> String {
            self.push_str(other);
            self
        }
    }
    impl AddAssign<&str> for String {
        #[inline]
        fn add_assign(&mut self, other: &str) {
            self.push_str(other);
        }
    }
    impl<I> ops::Index<I> for String
    where
        I: slice::SliceIndex<str>,
    {
        type Output = I::Output;
        #[inline]
        fn index(&self, index: I) -> &I::Output {
            index.index(self.as_str())
        }
    }
    impl<I> ops::IndexMut<I> for String
    where
        I: slice::SliceIndex<str>,
    {
        #[inline]
        fn index_mut(&mut self, index: I) -> &mut I::Output {
            index.index_mut(self.as_mut_str())
        }
    }
    impl ops::Deref for String {
        type Target = str;
        #[inline]
        fn deref(&self) -> &str {
            self.as_str()
        }
    }
    impl ops::DerefMut for String {
        #[inline]
        fn deref_mut(&mut self) -> &mut str {
            self.as_mut_str()
        }
    }
    pub type ParseError = !;
    impl FromStr for String {
        type Err = !;
        #[inline]
        fn from_str(s: &str) -> Result<String, !> {
            Ok(String::from(s))
        }
    }
    pub trait ToString {
        fn to_string(&self) -> String;
    }
    impl<T: fmt::Display + ?Sized> ToString for T {
        #[inline]
        fn to_string(&self) -> String {
            <Self as SpecToString>::spec_to_string(self)
        }
    }
    trait SpecToString {
        fn spec_to_string(&self) -> String;
    }
    impl<T: fmt::Display + ?Sized> SpecToString for T {
        #[inline]
        default fn spec_to_string(&self) -> String {
            let mut buf = String::new();
            let mut formatter =
                crate::fmt::Formatter::new(&mut buf, crate::fmt::FormattingOptions::new());
            fmt::Display::fmt(self, &mut formatter)
                .expect("a Display implementation returned an error unexpectedly");
            buf
        }
    }
    impl SpecToString for crate::ascii::Char {
        #[inline]
        fn spec_to_string(&self) -> String {
            self.as_str().to_owned()
        }
    }
    impl SpecToString for char {
        #[inline]
        fn spec_to_string(&self) -> String {
            String::from(self.encode_utf8(&mut [0; char::MAX_LEN_UTF8]))
        }
    }
    impl SpecToString for bool {
        #[inline]
        fn spec_to_string(&self) -> String {
            String::from(if *self { "true" } else { "false" })
        }
    }
    macro_rules! impl_to_string {
        ($($signed:ident, $unsigned:ident,)*) => {
            $(
            #[cfg(not(feature = "optimize_for_size"))]
            impl SpecToString for $signed {
                #[inline]
                fn spec_to_string(&self) -> String {
                    const SIZE: usize = $signed::MAX.ilog10() as usize + 1;
                    let mut buf = [crate::mem::MaybeUninit::<u8>::uninit(); SIZE];
                    let mut out;
                    if *self < 0 {
                        out = String::with_capacity(SIZE + 1);
                        out.push('-');
                    } else {
                        out = String::with_capacity(SIZE);
                    }
                    unsafe { out.push_str(self.unsigned_abs()._fmt(&mut buf)); }
                    out
                }
            }
            #[cfg(not(feature = "optimize_for_size"))]
            impl SpecToString for $unsigned {
                #[inline]
                fn spec_to_string(&self) -> String {
                    const SIZE: usize = $unsigned::MAX.ilog10() as usize + 1;
                    let mut buf = [crate::mem::MaybeUninit::<u8>::uninit(); SIZE];
                    unsafe { self._fmt(&mut buf).to_string() }
                }
            }
            )*
        }
    }
    impl_to_string! {
        i8, u8,
        i16, u16,
        i32, u32,
        i64, u64,
        isize, usize,
        i128, u128,
    }
    #[cfg(feature = "optimize_for_size")]
    impl SpecToString for u8 {
        #[inline]
        fn spec_to_string(&self) -> String {
            let mut buf = String::with_capacity(3);
            let mut n = *self;
            if n >= 10 {
                if n >= 100 {
                    buf.push((b'0' + n / 100) as char);
                    n %= 100;
                }
                buf.push((b'0' + n / 10) as char);
                n %= 10;
            }
            buf.push((b'0' + n) as char);
            buf
        }
    }
    #[cfg(feature = "optimize_for_size")]
    impl SpecToString for i8 {
        #[inline]
        fn spec_to_string(&self) -> String {
            let mut buf = String::with_capacity(4);
            if self.is_negative() {
                buf.push('-');
            }
            let mut n = self.unsigned_abs();
            if n >= 10 {
                if n >= 100 {
                    buf.push('1');
                    n -= 100;
                }
                buf.push((b'0' + n / 10) as char);
                n %= 10;
            }
            buf.push((b'0' + n) as char);
            buf
        }
    }
    macro_rules! to_string_str {
        {$($type:ty,)*} => {
            $(
                impl SpecToString for $type {
                    #[inline]
                    fn spec_to_string(&self) -> String {
                        let s: &str = self;
                        String::from(s)
                    }
                }
            )*
        };
    }
    to_string_str! {
        Cow<'_, str>,
        String,
        &&&&&&&&&&&&str,
        &&&&&&&&&&&str,
        &&&&&&&&&&str,
        &&&&&&&&&str,
        &&&&&&&&str,
        &&&&&&&str,
        &&&&&&str,
        &&&&&str,
        &&&&str,
        &&&str,
        &&str,
        &str,
        str,
    }
    impl SpecToString for fmt::Arguments<'_> {
        #[inline]
        fn spec_to_string(&self) -> String {
            crate::fmt::format(*self)
        }
    }
    impl AsRef<str> for String {
        #[inline]
        fn as_ref(&self) -> &str {
            self
        }
    }
    impl AsMut<str> for String {
        #[inline]
        fn as_mut(&mut self) -> &mut str {
            self
        }
    }
    impl AsRef<[u8]> for String {
        #[inline]
        fn as_ref(&self) -> &[u8] {
            self.as_bytes()
        }
    }
    impl From<&str> for String {
        #[inline]
        fn from(s: &str) -> String {
            s.to_owned()
        }
    }
    impl From<&mut str> for String {
        #[inline]
        fn from(s: &mut str) -> String {
            s.to_owned()
        }
    }
    impl From<&String> for String {
        #[inline]
        fn from(s: &String) -> String {
            s.clone()
        }
    }
    impl From<Box<str>> for String {
        fn from(s: Box<str>) -> String {
            s.into_string()
        }
    }
    impl From<String> for Box<str> {
        fn from(s: String) -> Box<str> {
            s.into_boxed_str()
        }
    }
    impl<'a> From<Cow<'a, str>> for String {
        fn from(s: Cow<'a, str>) -> String {
            s.into_owned()
        }
    }
    impl<'a> From<&'a str> for Cow<'a, str> {
        #[inline]
        fn from(s: &'a str) -> Cow<'a, str> {
            Cow::Borrowed(s)
        }
    }
    impl<'a> From<String> for Cow<'a, str> {
        #[inline]
        fn from(s: String) -> Cow<'a, str> {
            Cow::Owned(s)
        }
    }
    impl<'a> From<&'a String> for Cow<'a, str> {
        #[inline]
        fn from(s: &'a String) -> Cow<'a, str> {
            Cow::Borrowed(s.as_str())
        }
    }
    impl<'a> FromIterator<char> for Cow<'a, str> {
        fn from_iter<I: IntoIterator<Item = char>>(it: I) -> Cow<'a, str> {
            Cow::Owned(FromIterator::from_iter(it))
        }
    }
    impl<'a, 'b> FromIterator<&'b str> for Cow<'a, str> {
        fn from_iter<I: IntoIterator<Item = &'b str>>(it: I) -> Cow<'a, str> {
            Cow::Owned(FromIterator::from_iter(it))
        }
    }
    impl<'a> FromIterator<String> for Cow<'a, str> {
        fn from_iter<I: IntoIterator<Item = String>>(it: I) -> Cow<'a, str> {
            Cow::Owned(FromIterator::from_iter(it))
        }
    }
    impl<'a> FromIterator<crate::ascii::Char> for Cow<'a, str> {
        fn from_iter<I: IntoIterator<Item = crate::ascii::Char>>(it: I) -> Self {
            Cow::Owned(FromIterator::from_iter(it))
        }
    }
    impl From<String> for Vec<u8> {
        fn from(string: String) -> Vec<u8> {
            string.into_bytes()
        }
    }
    impl TryFrom<Vec<u8>> for String {
        type Error = FromUtf8Error;
        fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
            Self::from_utf8(bytes)
        }
    }
    impl fmt::Write for String {
        #[inline]
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.push_str(s);
            Ok(())
        }
        #[inline]
        fn write_char(&mut self, c: char) -> fmt::Result {
            self.push(c);
            Ok(())
        }
    }
    pub struct IntoChars {
        bytes: vec::IntoIter<u8>,
    }
    impl fmt::Debug for IntoChars {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("IntoChars").field(&self.as_str()).finish()
        }
    }
    impl IntoChars {
        #[inline]
        pub fn as_str(&self) -> &str {
            unsafe { str::from_utf8_unchecked(self.bytes.as_slice()) }
        }
        #[inline]
        pub fn into_string(self) -> String {
            unsafe { String::from_utf8_unchecked(self.bytes.collect()) }
        }
        #[inline]
        fn iter(&self) -> CharIndices<'_> {
            self.as_str().char_indices()
        }
    }
    impl Iterator for IntoChars {
        type Item = char;
        #[inline]
        fn next(&mut self) -> Option<char> {
            let mut iter = self.iter();
            match iter.next() {
                None => None,
                Some((_, ch)) => {
                    let offset = iter.offset();
                    self.bytes.nth(offset - 1);
                    Some(ch)
                }
            }
        }
        #[inline]
        fn count(self) -> usize {
            self.iter().count()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter().size_hint()
        }
        #[inline]
        fn last(mut self) -> Option<char> {
            self.next_back()
        }
    }
    impl DoubleEndedIterator for IntoChars {
        #[inline]
        fn next_back(&mut self) -> Option<char> {
            let len = self.as_str().len();
            let mut iter = self.iter();
            match iter.next_back() {
                None => None,
                Some((idx, ch)) => {
                    self.bytes.nth_back(len - idx - 1);
                    Some(ch)
                }
            }
        }
    }
    impl FusedIterator for IntoChars {}
    pub struct Drain<'a> {
        string: *mut String,
        start: usize,
        end: usize,
        iter: Chars<'a>,
    }
    impl fmt::Debug for Drain<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("Drain").field(&self.as_str()).finish()
        }
    }
    unsafe impl Sync for Drain<'_> {}
    unsafe impl Send for Drain<'_> {}
    impl Drop for Drain<'_> {
        fn drop(&mut self) {
            let self_vec = unsafe { &mut *(*self.string).as_mut_vec() };
            if self.start <= self.end && self.end <= self_vec.len() {
                self_vec.drain(self.start..self.end);
            }
        }
    }
    impl<'a> Drain<'a> {
        pub fn as_str(&self) -> &str {
            self.iter.as_str()
        }
    }
    impl<'a> AsRef<str> for Drain<'a> {
        fn as_ref(&self) -> &str {
            self.as_str()
        }
    }
    impl<'a> AsRef<[u8]> for Drain<'a> {
        fn as_ref(&self) -> &[u8] {
            self.as_str().as_bytes()
        }
    }
    impl Iterator for Drain<'_> {
        type Item = char;
        #[inline]
        fn next(&mut self) -> Option<char> {
            self.iter.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
        #[inline]
        fn last(mut self) -> Option<char> {
            self.next_back()
        }
    }
    impl DoubleEndedIterator for Drain<'_> {
        #[inline]
        fn next_back(&mut self) -> Option<char> {
            self.iter.next_back()
        }
    }
    impl FusedIterator for Drain<'_> {}
    impl From<char> for String {
        #[inline]
        fn from(c: char) -> Self {
            c.to_string()
        }
    }
    pub fn format(args: fmt::Arguments<'_>) -> String {
        #[cold]
        fn format_inner(args: fmt::Arguments<'_>) -> String {
            let capacity = args.estimated_capacity();
            let mut output = String::with_capacity(capacity);
            fmt::Write::write_fmt(&mut output, args).expect("a formatting trait implementation returned an error when the underlying stream did not");
            output
        }
        args.as_str().map_or_else(|| format_inner(args), ToOwned::to_owned)
    }
}
pub(crate) mod str_alloc {
    use crate::{borrow::{Borrow, BorrowMut, ToOwned}, boxed::Box, iter::FusedIterator, mem::{self, MaybeUninit}, ptr, slice::SliceIndex, slice_alloc::{Concat, Join}, str::{self, *, pattern::{DoubleEndedSearcher, Pattern, ReverseSearcher, Searcher, Utf8Pattern}}, string::String, unicode::conversions, vec::Vec};

    impl<S: Borrow<str>> Concat<str> for [S] {
        type Output = String;
        fn concat(slice: &Self) -> String {
            Join::join(slice, "")
        }
    }
    impl<S: Borrow<str>> Join<&str> for [S] {
        type Output = String;
        fn join(slice: &Self, sep: &str) -> String {
            unsafe { String::from_utf8_unchecked(join_generic_copy(slice, sep.as_bytes())) }
        }
    }
    macro_rules! specialize_for_lengths {
        ($separator:expr, $target:expr, $iter:expr; $($num:expr),*) => {{
            let mut target = $target;
            let iter = $iter;
            let sep_bytes = $separator;
            match $separator.len() {
                $(
                    $num => {
                        for s in iter {
                            copy_slice_and_advance!(target, sep_bytes);
                            let content_bytes = s.borrow().as_ref();
                            copy_slice_and_advance!(target, content_bytes);
                        }
                    },
                )*
                _ => {
                    for s in iter {
                        copy_slice_and_advance!(target, sep_bytes);
                        let content_bytes = s.borrow().as_ref();
                        copy_slice_and_advance!(target, content_bytes);
                    }
                }
            }
            target
        }}
    }
    macro_rules! copy_slice_and_advance {
        ($target:expr, $bytes:expr) => {
            let len = $bytes.len();
            let (head, tail) = { $target }.split_at_mut(len);
            head.copy_from_slice($bytes);
            $target = tail;
        };
    }
    fn join_generic_copy<B, T, S>(slice: &[S], sep: &[T]) -> Vec<T>
    where
        T: Copy,
        B: AsRef<[T]> + ?Sized,
        S: Borrow<B>,
    {
        let sep_len = sep.len();
        let mut iter = slice.iter();
        let first = match iter.next() {
            Some(first) => first.borrow().as_ref(),
            None => return vec![],
        };
        let reserved_len = sep_len
            .checked_mul(iter.len())
            .and_then(|n| n.checked_add(first.len()))
            .and_then(|n| {
                iter.clone().map(|s| s.borrow().as_ref().len()).fold(Some(n), |n, x| n?.checked_add(x))
            })
            .expect("attempt to join into collection with len > usize::MAX");
        let mut result = Vec::with_capacity(reserved_len);
        debug_assert!(result.capacity() >= reserved_len);
        result.extend_from_slice(first);
        let pos = result.len();
        debug_assert!(reserved_len >= pos);
        let target = unsafe { result.spare_capacity_mut().get_unchecked_mut(..reserved_len - pos) };
        let sep_uninit = unsafe { crate::slice::from_raw_parts(sep.as_ptr().cast(), sep.len()) };
        let iter_uninit = iter.map(|it| {
            let it = it.borrow().as_ref();
            unsafe { crate::slice::from_raw_parts(it.as_ptr().cast(), it.len()) }
        });
        let remain = specialize_for_lengths!(sep_uninit, target, iter_uninit; 0, 1, 2, 3, 4);
        let result_len = reserved_len - remain.len();
        unsafe {
            result.set_len(result_len);
        }
        result
    }
    fn map_uppercase_sigma(from: &str, i: usize) -> char {
        fn case_ignorable_then_cased<I: Iterator<Item = char>>(iter: I) -> bool {
            let mut iter = iter;
            match iter.find(|c| !c.is_case_ignorable()) {
                Some(c) => c.is_cased(),
                None => false,
            }
        }
        let is_word_final = case_ignorable_then_cased(from[..i].chars().rev())
            && !case_ignorable_then_cased(from[i + const { 'Σ'.len_utf8() }..].chars());
        if is_word_final { 'ς' } else { 'σ' }
    }
    impl Borrow<str> for String {
        #[inline]
        fn borrow(&self) -> &str {
            &self[..]
        }
    }
    impl BorrowMut<str> for String {
        #[inline]
        fn borrow_mut(&mut self) -> &mut str {
            &mut self[..]
        }
    }
    impl ToOwned for str {
        type Owned = String;
        #[inline]
        fn to_owned(&self) -> String {
            unsafe { String::from_utf8_unchecked(self.as_bytes().to_owned()) }
        }
        #[inline]
        fn clone_into(&self, target: &mut String) {
            target.clear();
            target.push_str(self);
        }
    }
    impl str {
        #[inline]
        pub fn into_boxed_bytes(self: Box<Self>) -> Box<[u8]> {
            self.into()
        }
        #[inline]
        pub fn replace<P: Pattern>(&self, from: P, to: &str) -> String {
            if let Some(from_byte) = match from.as_utf8_pattern() {
                Some(Utf8Pattern::StringPattern(s)) => match s.as_bytes() {
                    [from_byte] => Some(*from_byte),
                    _ => None,
                },
                Some(Utf8Pattern::CharPattern(c)) => c.as_ascii().map(|ascii_char| ascii_char.to_u8()),
                _ => None,
            } {
                if let [to_byte] = to.as_bytes() {
                    return unsafe { replace_ascii(self.as_bytes(), from_byte, *to_byte) };
                }
            }
            let default_capacity = match from.as_utf8_pattern() {
                Some(Utf8Pattern::StringPattern(s)) if s.len() <= to.len() => self.len(),
                Some(Utf8Pattern::CharPattern(c)) if c.len_utf8() <= to.len() => self.len(),
                _ => 0,
            };
            let mut result = String::with_capacity(default_capacity);
            let mut last_end = 0;
            for (start, part) in self.match_indices(from) {
                result.push_str(unsafe { self.get_unchecked(last_end..start) });
                result.push_str(to);
                last_end = start + part.len();
            }
            result.push_str(unsafe { self.get_unchecked(last_end..self.len()) });
            result
        }
        pub fn replacen<P: Pattern>(&self, pat: P, to: &str, count: usize) -> String {
            let mut result = String::with_capacity(32);
            let mut last_end = 0;
            for (start, part) in self.match_indices(pat).take(count) {
                result.push_str(unsafe { self.get_unchecked(last_end..start) });
                result.push_str(to);
                last_end = start + part.len();
            }
            result.push_str(unsafe { self.get_unchecked(last_end..self.len()) });
            result
        }
        pub fn to_lowercase(&self) -> String {
            let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_lowercase) };
            let prefix_len = s.len();
            for (i, c) in rest.char_indices() {
                if c == 'Σ' {
                    let sigma_lowercase = map_uppercase_sigma(self, prefix_len + i);
                    s.push(sigma_lowercase);
                } else {
                    match conversions::to_lower(c) {
                        [a, '\0', _] => s.push(a),
                        [a, b, '\0'] => {
                            s.push(a);
                            s.push(b);
                        }
                        [a, b, c] => {
                            s.push(a);
                            s.push(b);
                            s.push(c);
                        }
                    }
                }
            }
            s
        }
        pub fn word_to_titlecase(&self) -> String {
            let mut s = String::with_capacity(self.len());
            let mut chars = self.char_indices();
            'until_first_cased_char: for (_, c) in chars.by_ref() {
                if c.is_cased() {
                    s.extend(c.to_titlecase());
                    break 'until_first_cased_char;
                } else {
                    s.push(c);
                }
            }
            let remainder = chars.as_str();
            let rest_start = self.len() - remainder.len();
            let (ascii, rest) = unsafe { convert_while_ascii(remainder, u8::to_ascii_lowercase) };
            s.push_str(&ascii);
            let prefix_len = rest_start + ascii.len();
            for (i, c) in rest.char_indices() {
                if c == 'Σ' {
                    let sigma_lowercase = map_uppercase_sigma(self, prefix_len + i);
                    s.push(sigma_lowercase);
                } else {
                    match conversions::to_lower(c) {
                        [a, '\0', _] => s.push(a),
                        [a, b, '\0'] => {
                            s.push(a);
                            s.push(b);
                        }
                        [a, b, c] => {
                            s.push(a);
                            s.push(b);
                            s.push(c);
                        }
                    }
                }
            }
            s
        }
        pub fn to_uppercase(&self) -> String {
            let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_uppercase) };
            for c in rest.chars() {
                match conversions::to_upper(c) {
                    [a, '\0', _] => s.push(a),
                    [a, b, '\0'] => {
                        s.push(a);
                        s.push(b);
                    }
                    [a, b, c] => {
                        s.push(a);
                        s.push(b);
                        s.push(c);
                    }
                }
            }
            s
        }
        pub fn to_casefold_unnormalized(&self) -> String {
            let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_lowercase) };
            for c in rest.chars() {
                match conversions::to_casefold(c) {
                    [a, '\0', _] => s.push(a),
                    [a, b, '\0'] => {
                        s.push(a);
                        s.push(b);
                    }
                    [a, b, c] => {
                        s.push(a);
                        s.push(b);
                        s.push(c);
                    }
                }
            }
            s
        }
        #[inline]
        pub fn into_string(self: Box<Self>) -> String {
            let slice = Box::<[u8]>::from(self);
            unsafe { String::from_utf8_unchecked(slice.into_vec()) }
        }
        #[inline]
        pub fn repeat(&self, n: usize) -> String {
            unsafe { String::from_utf8_unchecked(self.as_bytes().repeat(n)) }
        }
        #[inline]
        pub fn to_ascii_uppercase(&self) -> String {
            let bytes = self.as_bytes().to_ascii_uppercase();
            unsafe { String::from_utf8_unchecked(bytes) }
        }
        #[inline]
        pub fn to_ascii_lowercase(&self) -> String {
            let bytes = self.as_bytes().to_ascii_lowercase();
            unsafe { String::from_utf8_unchecked(bytes) }
        }
    }
    #[inline]
    pub unsafe fn from_boxed_utf8_unchecked(v: Box<[u8]>) -> Box<str> {
        unsafe { Box::from_raw(Box::into_raw(v) as *mut str) }
    }
    #[inline]
    pub(crate) unsafe fn from_boxed_utf8_unchecked_in<A: crate::alloc::Allocator>(
        v: Box<[u8], A>,
    ) -> Box<str, A> {
        let (ptr, alloc) = Box::into_raw_with_allocator(v);
        unsafe { Box::from_raw_in(ptr as *mut str, alloc) }
    }
    #[inline]
    pub unsafe fn convert_while_ascii(s: &str, convert: fn(&u8) -> u8) -> (String, &str) {
        const N: usize = 16;
        let mut slice = s.as_bytes();
        let mut out = Vec::with_capacity(slice.len());
        let mut out_slice = out.spare_capacity_mut();
        let mut ascii_prefix_len = 0_usize;
        let mut is_ascii = [false; N];
        while slice.len() >= N {
            let chunk = unsafe { slice.get_unchecked(..N) };
            let out_chunk = unsafe { out_slice.get_unchecked_mut(..N) };
            for j in 0..N {
                is_ascii[j] = chunk[j] <= 127;
            }
            if is_ascii.iter().map(|x| *x as u8).sum::<u8>() as usize != N {
                break;
            }
            for j in 0..N {
                out_chunk[j] = MaybeUninit::new(convert(&chunk[j]));
            }
            ascii_prefix_len += N;
            slice = unsafe { slice.get_unchecked(N..) };
            out_slice = unsafe { out_slice.get_unchecked_mut(N..) };
        }
        while !slice.is_empty() {
            let byte = slice[0];
            if byte > 127 {
                break;
            }
            unsafe {
                *out_slice.get_unchecked_mut(0) = MaybeUninit::new(convert(&byte));
            }
            ascii_prefix_len += 1;
            slice = unsafe { slice.get_unchecked(1..) };
            out_slice = unsafe { out_slice.get_unchecked_mut(1..) };
        }
        unsafe { out.set_len(ascii_prefix_len) };
        let ascii_string = unsafe { String::from_utf8_unchecked(out) };
        let rest = unsafe { crate::str::from_utf8_unchecked(slice) };
        (ascii_string, rest)
    }
    #[inline]
    unsafe fn replace_ascii(utf8_bytes: &[u8], from: u8, to: u8) -> String {
        let result: Vec<u8> = utf8_bytes.iter().map(|b| if *b == from { to } else { *b }).collect();
        unsafe { String::from_utf8_unchecked(result) }
    }
}
