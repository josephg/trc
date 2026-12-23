// `BTreeMap`, `VecDeque` and their like, from library/alloc of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0), by tools/takealloc.py.
mod box_error {
    use crate::{alloc::Allocator, borrow::Cow, boxed::Box, error::{self, Error}, fmt, string::String, sync::Arc};
    impl<'a, E: Error + 'a> From<E> for Box<dyn Error + 'a> {
        fn from(err: E) -> Box<dyn Error + 'a> {
            Box::new(err)
        }
    }
    impl<'a, E: Error + Send + Sync + 'a> From<E> for Box<dyn Error + Send + Sync + 'a> {
        fn from(err: E) -> Box<dyn Error + Send + Sync + 'a> {
            Box::new(err)
        }
    }
    impl<'a> From<String> for Box<dyn Error + Send + Sync + 'a> {
        #[inline]
        fn from(err: String) -> Box<dyn Error + Send + Sync + 'a> {
            struct StringError(String);
            impl Error for StringError {}
            impl fmt::Display for StringError {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Display::fmt(&self.0, f)
                }
            }
            impl fmt::Debug for StringError {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    fmt::Debug::fmt(&self.0, f)
                }
            }
            Box::new(StringError(err))
        }
    }
    impl<'a> From<String> for Box<dyn Error + 'a> {
        fn from(str_err: String) -> Box<dyn Error + 'a> {
            let err1: Box<dyn Error + Send + Sync> = From::from(str_err);
            let err2: Box<dyn Error> = err1;
            err2
        }
    }
    impl<'a> From<&str> for Box<dyn Error + Send + Sync + 'a> {
        #[inline]
        fn from(err: &str) -> Box<dyn Error + Send + Sync + 'a> {
            From::from(String::from(err))
        }
    }
    impl<'a> From<&str> for Box<dyn Error + 'a> {
        fn from(err: &str) -> Box<dyn Error + 'a> {
            From::from(String::from(err))
        }
    }
    impl<'a, 'b> From<Cow<'b, str>> for Box<dyn Error + Send + Sync + 'a> {
        fn from(err: Cow<'b, str>) -> Box<dyn Error + Send + Sync + 'a> {
            From::from(String::from(err))
        }
    }
    impl<'a, 'b> From<Cow<'b, str>> for Box<dyn Error + 'a> {
        fn from(err: Cow<'b, str>) -> Box<dyn Error + 'a> {
            From::from(String::from(err))
        }
    }
    impl<T: Error + ?Sized + 'static, A: Allocator> Box<T, A> {
        fn downcast_error<Dst: 'static>(this: Self) -> Result<Box<Dst, A>, Self> {
            if crate::error::error_type_id::<T>(&this) == crate::any::TypeId::of::<Dst>() {
                Ok(unsafe { Self::cast_unchecked(this) })
            } else {
                Err(this)
            }
        }
    }
    impl dyn Error {
        #[inline]
        pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<dyn Error>> {
            Box::downcast_error(self)
        }
    }
    impl dyn Error + Send {
        #[inline]
        pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<dyn Error + Send>> {
            Box::downcast_error(self)
        }
    }
    impl dyn Error + Send + Sync {
        #[inline]
        pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<Self>> {
            Box::downcast_error(self)
        }
    }
    impl<E: Error, A: Allocator> Error for Box<E, A> {
        fn cause(&self) -> Option<&dyn Error> {
            Error::cause(&**self)
        }
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Error::source(&**self)
        }
        fn provide<'b>(&'b self, request: &mut error::Request<'b>) {
            Error::provide(&**self, request);
        }
    }
    impl<T: crate::error::Error + ?Sized> crate::error::Error for Arc<T> {
        fn cause(&self) -> Option<&dyn crate::error::Error> {
            crate::error::Error::cause(&**self)
        }
        fn source(&self) -> Option<&(dyn crate::error::Error + 'static)> {
            crate::error::Error::source(&**self)
        }
        fn provide<'a>(&'a self, req: &mut crate::error::Request<'a>) {
            crate::error::Error::provide(&**self, req);
        }
    }
    impl Error for crate::string::FromUtf8Error {}
    impl Error for crate::string::FromUtf16Error {}
    impl Error for crate::collections::TryReserveError {}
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
