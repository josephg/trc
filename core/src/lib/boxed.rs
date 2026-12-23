// `Box`, after library/alloc/src/boxed.rs of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0). What the language knows of it: docs/design/dyn.md, step 5.
pub mod boxed {
    use crate::{clone::CloneToUninit, alloc::{exchange_malloc, handle_alloc_error, AllocError, Allocator, AllocatorClone, Global, Layout, StaticAllocator}, cmp::Ordering, hash::{Hash, Hasher}, iter::{DoubleEndedIterator, ExactSizeIterator}, marker::{PhantomData, Unpin, Unsize}, mem::{self, ManuallyDrop, MaybeUninit, SizedTypeProperties}, ops::{CoerceUnsized, Deref, DerefMut, DispatchFromDyn, LegacyReceiver}, pin::Pin, ptr::{self, NonNull}};
    #[lang = "owned_box"] pub struct Box<T: ?Sized, A: Allocator = Global>(NonNull<T>, A, PhantomData<T>);
    unsafe impl<T: ?Sized + Send, A: Allocator + Send> Send for Box<T, A> {} unsafe impl<T: ?Sized + Sync, A: Allocator + Sync> Sync for Box<T, A> {}
    impl<T: ?Sized, A: Allocator> Unpin for Box<T, A> {}
    // Only frees: what is in the box is dropped by the compiler, which knows whether it is still there. It drops no fields after these fns.
    #[rustc_drops_only_contents] impl<T: ?Sized, A: Allocator> Drop for Box<T, A> { fn drop(&mut self) { unsafe { let l = Layout::for_value(self.0.as_ref()); if l.size() != 0 { self.1.deallocate(self.0.cast(), l); } ptr::drop_in_place(&mut self.1); } } }
    /// Called instead if all of it is there.
    #[lang = "box_drop"] pub trait BoxDrop { fn whole(&mut self); }
    impl<T: ?Sized, A: Allocator> BoxDrop for Box<T, A> { fn whole(&mut self) { unsafe { let l = Layout::for_value(self.0.as_ref()); ptr::drop_in_place(self.0.as_ptr()); if l.size() != 0 { self.1.deallocate(self.0.cast(), l); } ptr::drop_in_place(&mut self.1); } } }
    impl<T> Box<T> {
        #[inline] pub fn new(x: T) -> Self { unsafe { let p = exchange_malloc(mem::size_of::<T>(), mem::align_of::<T>()) as *mut T; p.write(x); Box(NonNull::new_unchecked(p), Global, PhantomData) } }
        #[inline] pub fn new_uninit() -> Box<MaybeUninit<T>> { unsafe { Box::from_raw(exchange_malloc(mem::size_of::<T>(), mem::align_of::<T>()) as *mut MaybeUninit<T>) } }
        #[inline] pub fn new_zeroed() -> Box<MaybeUninit<T>> { Self::new_zeroed_in(Global) }
        #[inline] pub fn pin(x: T) -> Pin<Box<T>> { Box::into_pin(Box::new(x)) }
        #[inline] pub fn try_new(x: T) -> Result<Self, AllocError> { Self::try_new_in(x, Global) }
        #[inline] pub fn try_new_uninit() -> Result<Box<MaybeUninit<T>>, AllocError> { Self::try_new_uninit_in(Global) }
        #[inline] pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> Box<U> { Box::new(f(*this)) }
    }
    impl<T, A: Allocator> Box<T, A> {
        pub fn new_in(x: T, alloc: A) -> Self { let b = Self::new_uninit_in(alloc); Box::write(b, x) }
        pub fn try_new_in(x: T, alloc: A) -> Result<Self, AllocError> { let b = Self::try_new_uninit_in(alloc)?; Ok(Box::write(b, x)) }
        pub fn new_uninit_in(alloc: A) -> Box<MaybeUninit<T>, A> { match Self::try_new_uninit_in(alloc) { Ok(m) => m, Err(_) => handle_alloc_error(T::LAYOUT) } }
        pub fn try_new_uninit_in(alloc: A) -> Result<Box<MaybeUninit<T>, A>, AllocError> { let p = if T::IS_ZST { NonNull::dangling() } else { alloc.allocate(T::LAYOUT)?.cast() }; Ok(Box(p, alloc, PhantomData)) }
        pub fn new_zeroed_in(alloc: A) -> Box<MaybeUninit<T>, A> { if T::IS_ZST { return Box(NonNull::dangling(), alloc, PhantomData); } match alloc.allocate_zeroed(T::LAYOUT) { Ok(p) => Box(p.cast(), alloc, PhantomData), Err(_) => handle_alloc_error(T::LAYOUT) } }
        pub fn pin_in(x: T, alloc: A) -> Pin<Self> where A: StaticAllocator { Self::into_pin(Self::new_in(x, alloc)) }
        pub fn into_boxed_slice(boxed: Self) -> Box<[T], A> { let (p, a) = Box::into_non_null_with_allocator(boxed); Box(p.cast_slice(1), a, PhantomData) }
        #[inline] pub fn into_inner(boxed: Self) -> T { *boxed }
        pub fn take(boxed: Self) -> (T, Box<MaybeUninit<T>, A>) { unsafe { let (p, a) = Box::into_non_null_with_allocator(boxed); (p.read(), Box(p.cast(), a, PhantomData)) } }
    }
    impl<T> Box<[T]> {
        pub fn new_uninit_slice(len: usize) -> Box<[MaybeUninit<T>]> { Self::new_uninit_slice_in(len, Global) }
    }
    impl<T, A: Allocator> Box<[T], A> {
        pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> { if self.len() == N { let (p, a) = Box::into_non_null_with_allocator(self); Ok(Box(p.cast(), a, PhantomData)) } else { Err(self) } }
        pub fn new_uninit_slice_in(len: usize, alloc: A) -> Box<[MaybeUninit<T>], A> {
            let Ok(l) = Layout::array::<T>(len) else { panic!("capacity overflow") };
            if l.size() == 0 { return Box(l.dangling_ptr().cast().cast_slice(len), alloc, PhantomData); }
            match alloc.allocate(l) { Ok(p) => Box(p.cast().cast_slice(len), alloc, PhantomData), Err(_) => handle_alloc_error(l) }
        }
    }
    impl<T, A: Allocator> Box<MaybeUninit<T>, A> {
        #[inline] pub unsafe fn assume_init(self) -> Box<T, A> { let (p, a) = Box::into_non_null_with_allocator(self); Box(p.cast(), a, PhantomData) }
        #[inline] pub fn write(mut boxed: Self, value: T) -> Box<T, A> { unsafe { (*boxed).write(value); boxed.assume_init() } }
    }
    impl<T, A: Allocator> Box<[MaybeUninit<T>], A> {
        #[inline] pub unsafe fn assume_init(self) -> Box<[T], A> { let (p, a) = Box::into_non_null_with_allocator(self); let n = p.len(); Box(p.as_non_null_ptr().cast().cast_slice(n), a, PhantomData) }
    }
    impl<T: ?Sized> Box<T> {
        #[inline] pub unsafe fn from_raw(raw: *mut T) -> Self { Box(NonNull::new_unchecked(raw), Global, PhantomData) }
        #[inline] pub unsafe fn from_non_null(ptr: NonNull<T>) -> Self { Box(ptr, Global, PhantomData) }
        #[inline] pub fn into_raw(b: Self) -> *mut T { let b = ManuallyDrop::new(b); b.0.as_ptr() }
        #[inline] pub fn into_non_null(b: Self) -> NonNull<T> { let b = ManuallyDrop::new(b); b.0 }
    }
    impl<T: ?Sized, A: Allocator> Box<T, A> {
        #[inline] pub unsafe fn from_raw_in(raw: *mut T, alloc: A) -> Self { Box(NonNull::new_unchecked(raw), alloc, PhantomData) }
        #[inline] pub unsafe fn from_non_null_in(raw: NonNull<T>, alloc: A) -> Self { Box(raw, alloc, PhantomData) }
        #[inline] pub fn into_non_null_with_allocator(b: Self) -> (NonNull<T>, A) { let b = ManuallyDrop::new(b); unsafe { (b.0, ptr::read(&b.1)) } }
        #[inline] pub fn into_raw_with_allocator(b: Self) -> (*mut T, A) { let (p, a) = Box::into_non_null_with_allocator(b); (p.as_ptr(), a) }
        #[inline] pub const fn allocator(b: &Self) -> &A { &b.1 }
        #[inline] pub fn as_ptr(b: &Self) -> *const T { b.0.as_ptr() as *const T }
        #[inline] pub fn as_mut_ptr(b: &mut Self) -> *mut T { b.0.as_ptr() }
        #[inline] pub fn leak<'a>(b: Self) -> &'a mut T where A: 'a { let b = ManuallyDrop::new(b); unsafe { &mut *b.0.as_ptr() } }
        #[inline] pub fn into_pin(boxed: Self) -> Pin<Self> where A: StaticAllocator { unsafe { Pin::new_unchecked(boxed) } }
    }
    impl<T: ?Sized, A: Allocator> Box<T, A> { pub(crate) unsafe fn cast_unchecked<U>(b: Self) -> Box<U, A> { let (p, a) = Box::into_non_null_with_allocator(b); Box(p.cast(), a, PhantomData) } }
    impl<T: ?Sized + CloneToUninit> Box<T> {
        #[inline] pub fn clone_from_ref(src: &T) -> Box<T> { Box::clone_from_ref_in(src, Global) }
        #[inline] pub fn try_clone_from_ref(src: &T) -> Result<Box<T>, AllocError> { Box::try_clone_from_ref_in(src, Global) }
    }
    impl<T: ?Sized + CloneToUninit, A: Allocator> Box<T, A> {
        pub fn clone_from_ref_in(src: &T, alloc: A) -> Box<T, A> { let l = Layout::for_value(src); match Box::try_clone_from_ref_in(src, alloc) { Ok(b) => b, Err(_) => handle_alloc_error(l) } }
        pub fn try_clone_from_ref_in(src: &T, alloc: A) -> Result<Box<T, A>, AllocError> {
            /// Frees the memory if a `clone` panics.
            struct Mem<'a, A: Allocator>(Layout, &'a A, NonNull<u8>);
            impl<A: Allocator> Drop for Mem<'_, A> { fn drop(&mut self) { unsafe { self.1.deallocate(self.2, self.0); } } }
            let l = Layout::for_value(src);
            let (p, m) = if l.size() == 0 { (l.dangling_ptr(), None) } else { let p = alloc.allocate(l)?.cast(); (p, Some(Mem(l, &alloc, p))) };
            let p: *mut u8 = p.as_ptr();
            unsafe { src.clone_to_uninit(p); }
            mem::forget(m);
            Ok(unsafe { Box::from_raw_in(p.with_metadata_of(src), alloc) })
        }
    }
    macro_rules! downcast { ($($t:ty),*) => { $( impl<A: Allocator> Box<$t, A> {
        pub fn downcast<T: crate::any::Any>(self) -> Result<Box<T, A>, Self> { if self.is::<T>() { unsafe { Ok(Box::cast_unchecked(self)) } } else { Err(self) } }
        pub unsafe fn downcast_unchecked<T: crate::any::Any>(self) -> Box<T, A> { unsafe { Box::cast_unchecked(self) } }
    } )* } }
    downcast! { dyn crate::any::Any, dyn crate::any::Any + Send, dyn crate::any::Any + Send + Sync }
    impl<T: ?Sized, A: Allocator> Deref for Box<T, A> { type Target = T; #[inline] fn deref(&self) -> &T { unsafe { &*(self.0.as_ptr() as *const T) } } }
    impl<T: ?Sized, A: Allocator> DerefMut for Box<T, A> { #[inline] fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.0.as_ptr() } } }
    impl<T: ?Sized, A: Allocator> LegacyReceiver for Box<T, A> {}
    unsafe impl<T: ?Sized, A: Allocator> crate::pin::PinSafePointer for Box<T, A> {}
    impl<F: ?Sized + crate::future::Future + Unpin, A: Allocator> crate::future::Future for Box<F, A> { type Output = F::Output; fn poll(mut self: Pin<&mut Self>, cx: &mut crate::task::Context<'_>) -> crate::task::Poll<F::Output> { F::poll(Pin::new(&mut *self), cx) } }
    impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Box<U, A>> for Box<T, A> {}
    impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Box<U>> for Box<T> {}
    impl<T: Default> Default for Box<T> { fn default() -> Self { Box::new(T::default()) } }
    impl<T> Default for Box<[T]> { fn default() -> Self { Box::new([]) } }
    impl Default for Box<str> { fn default() -> Self { Box::from("") } }
    impl<T: Clone, A: AllocatorClone> Clone for Box<T, A> { fn clone(&self) -> Self { Box::new_in((**self).clone(), self.1.clone()) } fn clone_from(&mut self, source: &Self) { (**self).clone_from(&**source); } }
    impl<T: Clone, A: AllocatorClone> Clone for Box<[T], A> {
        fn clone(&self) -> Self { copy_in(&**self, self.1.clone()) }
        fn clone_from(&mut self, source: &Self) { if self.len() == source.len() { let mut i = 0; while i < source.len() { self[i].clone_from(&source[i]); i += 1; } } else { *self = source.clone(); } }
    }
    impl Clone for Box<str> { fn clone(&self) -> Self { Box::from(&**self) } }
    fn copy_in<T: Clone, A: Allocator>(s: &[T], alloc: A) -> Box<[T], A> {
        /// What there is so far, if a `clone` panics.
        struct Part<'a, T, A: Allocator> { to: &'a mut Box<[MaybeUninit<T>], A>, n: usize }
        impl<T, A: Allocator> Drop for Part<'_, T, A> { fn drop(&mut self) { let mut i = 0; while i < self.n { unsafe { self.to[i].assume_init_drop(); } i += 1; } } }
        let mut b = Box::<[T], A>::new_uninit_slice_in(s.len(), alloc);
        let mut p = Part { to: &mut b, n: 0 };
        while p.n < s.len() { let x = s[p.n].clone(); p.to[p.n].write(x); p.n += 1; }
        mem::forget(p);
        unsafe { b.assume_init() }
    }
    impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Box<T, A> { #[inline] fn eq(&self, other: &Self) -> bool { PartialEq::eq(&**self, &**other) } #[inline] fn ne(&self, other: &Self) -> bool { PartialEq::ne(&**self, &**other) } }
    impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Box<T, A> { #[inline] fn partial_cmp(&self, other: &Self) -> Option<Ordering> { PartialOrd::partial_cmp(&**self, &**other) } }
    impl<T: ?Sized + Ord, A: Allocator> Ord for Box<T, A> { #[inline] fn cmp(&self, other: &Self) -> Ordering { Ord::cmp(&**self, &**other) } }
    impl<T: ?Sized + Eq, A: Allocator> Eq for Box<T, A> {}
    impl<T: ?Sized + Hash, A: Allocator> Hash for Box<T, A> { fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state); } }
    impl<T: ?Sized + Hasher, A: Allocator> Hasher for Box<T, A> { fn finish(&self) -> u64 { (**self).finish() } fn write(&mut self, bytes: &[u8]) { (**self).write(bytes) } }
    use crate::fmt;
    impl<T: fmt::Debug + ?Sized, A: Allocator> fmt::Debug for Box<T, A> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&**self, f) } }
    impl<T: fmt::Display + ?Sized, A: Allocator> fmt::Display for Box<T, A> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Display::fmt(&**self, f) } }
    impl<T: ?Sized, A: Allocator> fmt::Pointer for Box<T, A> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { let ptr: *const T = &**self; fmt::Pointer::fmt(&ptr, f) } }
    /// Of `str`.
    pub unsafe fn from_boxed_utf8_unchecked(v: Box<[u8]>) -> Box<str> { Box::from_raw(Box::into_raw(v) as *mut str) }
    impl<T: ?Sized, A: Allocator> crate::borrow::Borrow<T> for Box<T, A> { fn borrow(&self) -> &T { &**self } }
    impl<T: ?Sized, A: Allocator> crate::borrow::BorrowMut<T> for Box<T, A> { fn borrow_mut(&mut self) -> &mut T { &mut **self } }
    impl<T: ?Sized> Default for crate::pin::Pin<Box<T>> where Box<T>: Default { fn default() -> Self { Box::into_pin(Box::<T>::default()) } }
    impl<T: ?Sized, A: Allocator> AsRef<T> for Box<T, A> { fn as_ref(&self) -> &T { &**self } }
    impl<T: ?Sized, A: Allocator> AsMut<T> for Box<T, A> { fn as_mut(&mut self) -> &mut T { &mut **self } }
}
