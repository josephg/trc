// Allocation: what core::alloc, alloc::alloc and std::alloc have, from the Rust library, library/core/src/alloc, library/core/src/mem/alignment.rs,
// library/alloc/src/alloc.rs and library/std/src/alloc.rs, without documentation, attributes of stability, checks of preconditions and allocation in constants.
// Copyright (c) The Rust Project Contributors, MIT or Apache-2.0, see https://github.com/rust-lang/rust/blob/main/COPYRIGHT.
pub(crate) mod alignment {
    use crate::{cmp, hash, mem, num};
    #[derive(Copy, Clone, PartialEq, Eq)]
    #[repr(transparent)]
    pub struct Alignment {
        _inner_repr_trick: AlignmentEnum,
    }
    const _: () = assert!(size_of::<Alignment>() == size_of::<usize>());
    const _: () = assert!(align_of::<Alignment>() == align_of::<usize>());
    fn _alignment_can_be_structurally_matched(a: Alignment) -> bool {
        matches!(a, Alignment::MIN)
    }
    impl Alignment {
        pub const MIN: Self = Self::new(1).unwrap();
        #[inline]
        pub const fn of<T>() -> Self {
            <T as mem::SizedTypeProperties>::ALIGNMENT
        }
        #[inline]
        pub const fn of_val<T: ?Sized>(val: &T) -> Self {
            let align = mem::align_of_val(val);
            unsafe { Alignment::new_unchecked(align) }
        }
        #[inline]
        pub const unsafe fn of_val_raw<T: ?Sized>(val: *const T) -> Self {
            let align = unsafe { mem::align_of_val_raw(val) };
            unsafe { Alignment::new_unchecked(align) }
        }
        #[inline]
        pub const fn new(align: usize) -> Option<Self> {
            if align.is_power_of_two() {
                Some(unsafe { Self::new_unchecked(align) })
            } else {
                None
            }
        }
        #[inline]
        pub const unsafe fn new_unchecked(align: usize) -> Self {
            unsafe { mem::transmute::<usize, Alignment>(align) }
        }
        #[inline]
        pub const fn as_usize(self) -> usize {
            unsafe { mem::transmute::<Alignment, usize>(self) }
        }
            #[inline]
        pub const fn log2(self) -> u32 {
            self.as_usize().trailing_zeros()
        }
        #[inline]
        pub const fn mask(self) -> usize {
            !(unsafe { self.as_usize().unchecked_sub(1) })
        }
        pub(crate) const fn max(a: Self, b: Self) -> Self {
            if a.as_usize() > b.as_usize() { a } else { b }
        }
    }
    impl TryFrom<usize> for Alignment {
        type Error = num::TryFromIntError;
        #[inline]
        fn try_from(align: usize) -> Result<Alignment, Self::Error> {
            Self::new(align).ok_or(num::TryFromIntError(num::IntErrorKind::NotAPowerOfTwo))
        }
    }
    impl From<Alignment> for usize {
        #[inline]
        fn from(align: Alignment) -> usize {
            align.as_usize()
        }
    }
    impl cmp::Ord for Alignment {
        #[inline]
        fn cmp(&self, other: &Self) -> cmp::Ordering {
            self.as_usize().cmp(&other.as_usize())
        }
    }
    impl cmp::PartialOrd for Alignment {
        #[inline]
        fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
            Some(self.cmp(other))
        }
    }
    impl hash::Hash for Alignment {
        #[inline]
        fn hash<H: hash::Hasher>(&self, state: &mut H) {
            self.as_usize().hash(state)
        }
    }
    impl crate::fmt::Debug for Alignment {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            write!(f, "{} (1 << {})", self.as_usize(), self.log2())
        }
    }
    impl Default for Alignment {
        fn default() -> Alignment {
            Alignment::MIN
        }
    }
    macro_rules! shifts { ($($n:ident $x:literal)*) => { #[derive(Copy, Clone, PartialEq, Eq)] #[repr(usize)] enum AlignmentEnum { $($n = 1 << $x),* } } }
    #[cfg(target_pointer_width = "32")] shifts! { _Align1Shl0 0 _Align1Shl1 1 _Align1Shl2 2 _Align1Shl3 3 _Align1Shl4 4 _Align1Shl5 5 _Align1Shl6 6 _Align1Shl7 7 _Align1Shl8 8 _Align1Shl9 9 _Align1Shl10 10 _Align1Shl11 11 _Align1Shl12 12 _Align1Shl13 13 _Align1Shl14 14 _Align1Shl15 15 _Align1Shl16 16 _Align1Shl17 17 _Align1Shl18 18 _Align1Shl19 19 _Align1Shl20 20 _Align1Shl21 21 _Align1Shl22 22 _Align1Shl23 23 _Align1Shl24 24 _Align1Shl25 25 _Align1Shl26 26 _Align1Shl27 27 _Align1Shl28 28 _Align1Shl29 29 _Align1Shl30 30 _Align1Shl31 31 }
    #[cfg(target_pointer_width = "64")] shifts! { _Align1Shl0 0 _Align1Shl1 1 _Align1Shl2 2 _Align1Shl3 3 _Align1Shl4 4 _Align1Shl5 5 _Align1Shl6 6 _Align1Shl7 7 _Align1Shl8 8 _Align1Shl9 9 _Align1Shl10 10 _Align1Shl11 11 _Align1Shl12 12 _Align1Shl13 13 _Align1Shl14 14 _Align1Shl15 15 _Align1Shl16 16 _Align1Shl17 17 _Align1Shl18 18 _Align1Shl19 19 _Align1Shl20 20 _Align1Shl21 21 _Align1Shl22 22 _Align1Shl23 23 _Align1Shl24 24 _Align1Shl25 25 _Align1Shl26 26 _Align1Shl27 27 _Align1Shl28 28 _Align1Shl29 29 _Align1Shl30 30 _Align1Shl31 31 _Align1Shl32 32 _Align1Shl33 33 _Align1Shl34 34 _Align1Shl35 35 _Align1Shl36 36 _Align1Shl37 37 _Align1Shl38 38 _Align1Shl39 39 _Align1Shl40 40 _Align1Shl41 41 _Align1Shl42 42 _Align1Shl43 43 _Align1Shl44 44 _Align1Shl45 45 _Align1Shl46 46 _Align1Shl47 47 _Align1Shl48 48 _Align1Shl49 49 _Align1Shl50 50 _Align1Shl51 51 _Align1Shl52 52 _Align1Shl53 53 _Align1Shl54 54 _Align1Shl55 55 _Align1Shl56 56 _Align1Shl57 57 _Align1Shl58 58 _Align1Shl59 59 _Align1Shl60 60 _Align1Shl61 61 _Align1Shl62 62 _Align1Shl63 63 }
}
pub mod alloc {
    pub use self::{global::GlobalAlloc, layout::{Layout, LayoutError}};
    pub type LayoutErr = LayoutError;
    use crate::{cmp, hint, ptr::{self, NonNull}};
    mod layout {
        use crate::intrinsics::{self, unchecked_add, unchecked_mul, unchecked_sub};
        use crate::mem::{Alignment, SizedTypeProperties};
        use crate::ptr::NonNull;
        use crate::mem;
        #[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
        #[lang = "alloc_layout"]
        pub struct Layout {
            size: usize,
            align: Alignment,
        }
        impl Layout {
            #[inline]
            pub const fn from_size_align(size: usize, align: usize) -> Result<Self, LayoutError> {
                if Layout::is_size_align_valid(size, align) {
                    unsafe { Ok(Layout { size, align: mem::transmute(align) }) }
                } else {
                    Err(LayoutError)
                }
            }
            #[inline]
            const fn is_size_align_valid(size: usize, align: usize) -> bool {
                let Some(alignment) = Alignment::new(align) else { return false };
                Self::is_size_alignment_valid(size, alignment)
            }
            const fn is_size_alignment_valid(size: usize, alignment: Alignment) -> bool {
                size <= Self::max_size_for_alignment(alignment)
            }
            #[inline]
            const fn max_size_for_alignment(alignment: Alignment) -> usize {
                unsafe { unchecked_sub(isize::MAX as usize + 1, alignment.as_usize()) }
            }
            #[inline]
            pub(crate) const fn from_size_alignment(
                size: usize,
                alignment: Alignment,
            ) -> Result<Self, LayoutError> {
                if Layout::is_size_alignment_valid(size, alignment) {
                    Ok(Layout { size, align: alignment })
                } else {
                    Err(LayoutError)
                }
            }
            #[inline]
            pub const unsafe fn from_size_align_unchecked(size: usize, align: usize) -> Self {
                unsafe { Layout { size, align: mem::transmute(align) } }
            }
            #[inline]
            pub(crate) const unsafe fn from_size_alignment_unchecked(size: usize, alignment: Alignment) -> Self {
                Layout { size, align: alignment }
            }
            #[inline]
            pub const fn size(&self) -> usize {
                self.size
            }
            #[inline]
            pub const fn align(&self) -> usize {
                self.align.as_usize()
            }
            #[inline]
            pub(crate) const fn alignment(&self) -> Alignment {
                self.align
            }
            #[inline]
            pub const fn new<T>() -> Self {
                <T as SizedTypeProperties>::LAYOUT
            }
            #[inline]
            pub const fn for_value<T: ?Sized>(t: &T) -> Self {
                let (size, alignment) = (size_of_val(t), Alignment::of_val(t));
                unsafe { Layout::from_size_alignment_unchecked(size, alignment) }
            }
            #[inline]
            pub const unsafe fn for_value_raw<T: ?Sized>(val: *const T) -> Self {
                let (size, alignment) = unsafe { (mem::size_of_val_raw(val), Alignment::of_val_raw(val)) };
                unsafe { Layout::from_size_alignment_unchecked(size, alignment) }
            }
            #[inline]
            pub const fn dangling_ptr(&self) -> NonNull<u8> {
                unsafe { NonNull::new_unchecked(self.align() as *mut u8) }
            }
            #[inline]
            pub const fn align_to(&self, align: usize) -> Result<Self, LayoutError> {
                if let Some(alignment) = Alignment::new(align) {
                    self.adjust_alignment_to(alignment)
                } else {
                    Err(LayoutError)
                }
            }
            #[inline]
            pub(crate) const fn adjust_alignment_to(&self, alignment: Alignment) -> Result<Self, LayoutError> {
                Layout::from_size_alignment(self.size, Alignment::max(self.align, alignment))
            }
            #[inline]
            pub(crate) const fn padding_needed_for(&self, alignment: Alignment) -> usize {
                let len_rounded_up = self.size_rounded_up_to_custom_alignment(alignment);
                unsafe { unchecked_sub(len_rounded_up, self.size) }
            }
            #[inline]
            const fn size_rounded_up_to_custom_alignment(&self, alignment: Alignment) -> usize {
                unsafe {
                    let align_m1 = unchecked_sub(alignment.as_usize(), 1);
                    unchecked_add(self.size, align_m1) & !align_m1
                }
            }
            #[inline]
            pub const fn pad_to_align(&self) -> Layout {
                let new_size = self.size_rounded_up_to_custom_alignment(self.align);
                unsafe { Layout::from_size_alignment_unchecked(new_size, self.alignment()) }
            }
            #[inline]
            pub const fn repeat(&self, n: usize) -> Result<(Self, usize), LayoutError> {
                let padded = self.pad_to_align();
                let Ok(result) = (if let Some(k) = n.checked_sub(1) {
                    let Ok(repeated) = padded.repeat_packed(k) else {
                        return Err(LayoutError);
                    };
                    repeated.extend_packed(*self)
                } else {
                    debug_assert!(n == 0);
                    self.repeat_packed(0)
                }) else {
                    return Err(LayoutError);
                };
                Ok((result, padded.size()))
            }
            #[inline]
            pub const fn extend(&self, next: Self) -> Result<(Self, usize), LayoutError> {
                let new_alignment = Alignment::max(self.align, next.align);
                let offset = self.size_rounded_up_to_custom_alignment(next.align);
                let new_size = unsafe { unchecked_add(offset, next.size) };
                if let Ok(layout) = Layout::from_size_alignment(new_size, new_alignment) {
                    Ok((layout, offset))
                } else {
                    Err(LayoutError)
                }
            }
            #[inline]
            pub const fn repeat_packed(&self, n: usize) -> Result<Self, LayoutError> {
                if intrinsics::is_val_statically_known(self.size) {
                    let Layout { size: element_size, align: alignment } = *self;
                    if element_size != 0 && n > Layout::max_size_for_alignment(alignment) / element_size {
                        return Err(LayoutError);
                    }
                    let array_size = unsafe { unchecked_mul(element_size, n) };
                    unsafe { Ok(Layout::from_size_alignment_unchecked(array_size, alignment)) }
                } else if let Some(size) = self.size.checked_mul(n) {
                    Layout::from_size_alignment(size, self.align)
                } else {
                    Err(LayoutError)
                }
            }
            #[inline]
            pub const fn extend_packed(&self, next: Self) -> Result<Self, LayoutError> {
                let new_size = unsafe { unchecked_add(self.size, next.size) };
                Layout::from_size_alignment(new_size, self.align)
            }
            #[inline]
            pub const fn array<T>(n: usize) -> Result<Self, LayoutError> {
                T::LAYOUT.repeat_packed(n)
            }
        }
        pub type LayoutErr = LayoutError;
        #[non_exhaustive]
        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct LayoutError;
        impl crate::fmt::Display for LayoutError { fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result { f.write_str("invalid parameters to Layout::from_size_align") } }
    }
    mod global {
        use super::{AllocError, Allocator, GlobalAllocator, Layout};
        use crate::hint::assert_unchecked;
        use crate::ptr::NonNull;
        use crate::{cmp, ptr};
        pub unsafe trait GlobalAlloc {
            unsafe fn alloc(&self, layout: Layout) -> *mut u8;
            unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout);
            unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
                let size = layout.size();
                let ptr = unsafe { self.alloc(layout) };
                if !ptr.is_null() {
                    unsafe { ptr::write_bytes(ptr, 0, size) };
                }
                ptr
            }
            unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
                let alignment = layout.alignment();
                let new_layout = unsafe { Layout::from_size_alignment_unchecked(new_size, alignment) };
                let new_ptr = unsafe { self.alloc(new_layout) };
                if !new_ptr.is_null() {
                    unsafe {
                        ptr::copy_nonoverlapping(ptr, new_ptr, cmp::min(layout.size(), new_size));
                        self.dealloc(ptr, layout);
                    }
                }
                new_ptr
            }
        }
        unsafe impl<A> GlobalAlloc for A
        where
            A: GlobalAllocator + ?Sized,
        {
            unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
                unsafe { assert_unchecked(layout.size() != 0) };
                match self.allocate(layout) {
                    Ok(ptr) => ptr.cast().as_ptr(),
                    Err(AllocError) => ptr::null_mut(),
                }
            }
            unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
                unsafe { assert_unchecked(layout.size() != 0) };
                let ptr = unsafe { NonNull::new_unchecked(ptr) };
                unsafe { self.deallocate(ptr, layout) };
            }
            unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
                unsafe { assert_unchecked(layout.size() != 0) };
                match self.allocate_zeroed(layout) {
                    Ok(ptr) => ptr.cast().as_ptr(),
                    Err(AllocError) => ptr::null_mut(),
                }
            }
            unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
                unsafe { assert_unchecked(layout.size() != 0) };
                unsafe { assert_unchecked(new_size != 0) };
                let ptr = unsafe { NonNull::new_unchecked(ptr) };
                let alignment = layout.alignment();
                let new_layout = unsafe { Layout::from_size_alignment_unchecked(new_size, alignment) };
                let ptr = unsafe {
                    if new_size >= layout.size() {
                        self.grow(ptr, layout, new_layout)
                    } else {
                        self.shrink(ptr, layout, new_layout)
                    }
                };
                match ptr {
                    Ok(ptr) => ptr.cast().as_ptr(),
                    Err(AllocError) => ptr::null_mut(),
                }
            }
        }
    }
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct AllocError;
    impl crate::fmt::Display for AllocError { fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result { f.write_str("memory allocation failed") } }
    pub unsafe trait Allocator {
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            let ptr = self.allocate(layout)?;
            unsafe { ptr.as_non_null_ptr().as_ptr().write_bytes(0, ptr.len()) }
            Ok(ptr)
        }
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout);
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() >= old_layout.size(),
                "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
            );
            let new_ptr = self.allocate(new_layout)?;
            unsafe {
                ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_layout.size());
                self.deallocate(ptr, old_layout);
            }
            Ok(new_ptr)
        }
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() >= old_layout.size(),
                "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
            );
            let new_ptr = self.allocate_zeroed(new_layout)?;
            unsafe {
                ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_layout.size());
                self.deallocate(ptr, old_layout);
            }
            Ok(new_ptr)
        }
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() <= old_layout.size(),
                "`new_layout.size()` must be smaller than or equal to `old_layout.size()`"
            );
            let new_ptr = self.allocate(new_layout)?;
            unsafe {
                ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), new_layout.size());
                self.deallocate(ptr, old_layout);
            }
            Ok(new_ptr)
        }
    }
    pub unsafe trait GlobalAllocator: StaticAllocator + Sync + 'static {}
    pub unsafe trait AllocatorClone: Allocator + Clone {}
    pub unsafe trait StaticAllocator: Allocator {}
    unsafe impl<A> Allocator for &A
    where
        A: Allocator + ?Sized,
    {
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
    unsafe impl<A> Allocator for &mut A
    where
        A: Allocator + ?Sized,
    {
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
    unsafe impl<A: Allocator + ?Sized> AllocatorClone for &A {}
    unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &A {}
    unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &mut A {}
    pub trait AllocatorNightly: Allocator {}
    impl<A: Allocator + ?Sized> AllocatorNightly for &A {}
    impl<A: Allocator + ?Sized> AllocatorNightly for &mut A {}
    // With `#[global_allocator] static A: T`, the four below become calls of these with `&A`.
    unsafe fn __global_alloc<T: GlobalAlloc>(a: &T, size: usize, align: usize) -> *mut u8 { a.alloc(Layout::from_size_align_unchecked(size, align)) }
    unsafe fn __global_dealloc<T: GlobalAlloc>(a: &T, ptr: *mut u8, size: usize, align: usize) { a.dealloc(ptr, Layout::from_size_align_unchecked(size, align)) }
    unsafe fn __global_realloc<T: GlobalAlloc>(a: &T, ptr: *mut u8, size: usize, align: usize, new_size: usize) -> *mut u8 { a.realloc(ptr, Layout::from_size_align_unchecked(size, align), new_size) }
    unsafe fn __global_alloc_zeroed<T: GlobalAlloc>(a: &T, size: usize, align: usize) -> *mut u8 { a.alloc_zeroed(Layout::from_size_align_unchecked(size, align)) }
    /// What `Global` calls: those of the `#[global_allocator]` take their place if there is one.
    unsafe fn __rust_alloc(size: usize, align: usize) -> *mut u8 { imp::alloc(Layout::from_size_align_unchecked(size, align)) }
    unsafe fn __rust_dealloc(ptr: *mut u8, size: usize, align: usize) { imp::dealloc(ptr, Layout::from_size_align_unchecked(size, align)) }
    unsafe fn __rust_realloc(ptr: *mut u8, size: usize, align: usize, new_size: usize) -> *mut u8 { imp::realloc_(ptr, Layout::from_size_align_unchecked(size, align), new_size) }
    unsafe fn __rust_alloc_zeroed(size: usize, align: usize) -> *mut u8 { imp::alloc_zeroed(Layout::from_size_align_unchecked(size, align)) }
    #[cold] pub fn handle_alloc_error(layout: Layout) -> ! { panic!("memory allocation failed") }
    /// Memory for a value of that size and alignment: what `Box::new` calls.
    pub(crate) unsafe fn exchange_malloc(size: usize, align: usize) -> *mut u8 {
        if size == 0 { return align as *mut u8; }
        let p = __rust_alloc(size, align);
        if p.is_null() { handle_alloc_error(Layout::from_size_align_unchecked(size, align)) }
        p
    }
    #[derive(Copy, Clone, Debug, Default)]
    #[lang = "global_alloc_ty"]
    pub struct Global;
    unsafe impl crate::alloc::AllocatorClone for Global {}
    unsafe impl crate::alloc::StaticAllocator for Global {}
    #[inline]
    pub unsafe fn alloc(layout: Layout) -> *mut u8 {
        unsafe {
            __rust_alloc(layout.size(), layout.align())
        }
    }
    #[inline]
    pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
        unsafe { dealloc_nonnull(NonNull::new_unchecked(ptr), layout) }
    }
    #[inline]
    unsafe fn dealloc_nonnull(ptr: NonNull<u8>, layout: Layout) {
        unsafe { __rust_dealloc(ptr.as_ptr(), layout.size(), layout.align()) }
    }
    #[inline]
    pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        unsafe { realloc_nonnull(NonNull::new_unchecked(ptr), layout, new_size) }
    }
    #[inline]
    unsafe fn realloc_nonnull(ptr: NonNull<u8>, layout: Layout, new_size: usize) -> *mut u8 {
        unsafe { __rust_realloc(ptr.as_ptr(), layout.size(), layout.align(), new_size) }
    }
    #[inline]
    pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
        unsafe {
            __rust_alloc_zeroed(layout.size(), layout.align())
        }
    }
    impl Global {
        #[inline]
        fn alloc_impl(&self, layout: Layout, zeroed: bool) -> Result<NonNull<[u8]>, AllocError> {
            match layout.size() {
                0 => Ok(layout.dangling_ptr().cast_slice(0)),
                size => unsafe {
                    let raw_ptr = if zeroed { alloc_zeroed(layout) } else { alloc(layout) };
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    Ok(ptr.cast_slice(size))
                },
            }
        }
        #[inline]
        unsafe fn grow_impl(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
            zeroed: bool,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() >= old_layout.size(),
                "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
            );
            match old_layout.size() {
                0 => self.alloc_impl(new_layout, zeroed),
                old_size if old_layout.align() == new_layout.align() => unsafe {
                    let new_size = new_layout.size();
                    hint::assert_unchecked(new_size >= old_layout.size());
                    let raw_ptr = realloc_nonnull(ptr, old_layout, new_size);
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    if zeroed {
                        raw_ptr.add(old_size).write_bytes(0, new_size - old_size);
                    }
                    Ok(ptr.cast_slice(new_size))
                },
                old_size => unsafe {
                    let new_ptr = self.alloc_impl(new_layout, zeroed)?;
                    ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_size);
                    self.deallocate(ptr, old_layout);
                    Ok(new_ptr)
                },
            }
        }
        #[inline]
        unsafe fn shrink_impl(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() <= old_layout.size(),
                "`new_layout.size()` must be smaller than or equal to `old_layout.size()`"
            );
            match new_layout.size() {
                0 => unsafe {
                    self.deallocate(ptr, old_layout);
                    Ok(new_layout.dangling_ptr().cast_slice(0))
                },
                new_size if old_layout.align() == new_layout.align() => unsafe {
                    hint::assert_unchecked(new_size <= old_layout.size());
                    let raw_ptr = realloc_nonnull(ptr, old_layout, new_size);
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    Ok(ptr.cast_slice(new_size))
                },
                new_size => unsafe {
                    let new_ptr = self.allocate(new_layout)?;
                    ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), new_size);
                    self.deallocate(ptr, old_layout);
                    Ok(new_ptr)
                },
            }
        }
    }
    unsafe impl Allocator for Global {
        #[inline]
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            self.alloc_impl(layout, false)
        }
        #[inline]
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            self.alloc_impl(layout, true)
        }
        #[inline]
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
            if layout.size() != 0 { unsafe { dealloc_nonnull(ptr, layout) } }
        }
        #[inline]
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { self.grow_impl(ptr, old_layout, new_layout, false) }
        }
        #[inline]
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { self.grow_impl(ptr, old_layout, new_layout, true) }
        }
        #[inline]
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { self.shrink_impl(ptr, old_layout, new_layout) }
        }
    }
    impl AllocatorNightly for Global {}
    /// The allocator of the system, `library/std/src/sys/alloc/unix.rs`.
    #[derive(Copy, Clone, Debug, Default)] pub struct System;
    unsafe impl AllocatorClone for System {} unsafe impl StaticAllocator for System {} unsafe impl GlobalAllocator for System {} impl AllocatorNightly for System {}
    mod imp {
        use super::Layout;
        use crate::ptr;
        #[cfg(target_arch = "wasm32")] const MIN_ALIGN: usize = 8;
        #[cfg(not(target_arch = "wasm32"))] const MIN_ALIGN: usize = 16;
        unsafe extern "C" { fn malloc(size: usize) -> *mut u8; fn calloc(n: usize, size: usize) -> *mut u8; fn realloc(ptr: *mut u8, size: usize) -> *mut u8; fn free(ptr: *mut u8); fn posix_memalign(out: *mut *mut u8, align: usize, size: usize) -> i32; }
        unsafe fn aligned_malloc(layout: &Layout) -> *mut u8 { let mut out = ptr::null_mut(); let align = layout.align().max(crate::mem::size_of::<usize>()); if posix_memalign(&mut out, align, layout.size()) != 0 { ptr::null_mut() } else { out } }
        #[inline] pub unsafe fn alloc(layout: Layout) -> *mut u8 { if layout.align() <= MIN_ALIGN && layout.align() <= layout.size() { malloc(layout.size()) } else { aligned_malloc(&layout) } }
        #[inline] pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
            if layout.align() <= MIN_ALIGN && layout.align() <= layout.size() { return calloc(layout.size(), 1); }
            let ptr = alloc(layout);
            if !ptr.is_null() { ptr::write_bytes(ptr, 0, layout.size()); }
            ptr
        }
        #[inline] pub unsafe fn dealloc(ptr: *mut u8, _layout: Layout) { free(ptr) }
        pub unsafe fn realloc_(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if layout.align() <= MIN_ALIGN && layout.align() <= new_size { return realloc(ptr, new_size); }
            let new_ptr = alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !new_ptr.is_null() { ptr::copy_nonoverlapping(ptr, new_ptr, usize::min(layout.size(), new_size)); dealloc(ptr, layout); }
            new_ptr
        }
    }
    impl System {
        #[inline]
        fn alloc_impl(&self, layout: Layout, zeroed: bool) -> Result<NonNull<[u8]>, AllocError> {
            match layout.size() {
                0 => Ok(layout.dangling_ptr().cast_slice(0)),
                size => unsafe {
                    let raw_ptr = if zeroed { imp::alloc_zeroed(layout) } else { imp::alloc(layout) };
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    Ok(ptr.cast_slice(size))
                },
            }
        }
        #[inline]
        unsafe fn grow_impl(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
            zeroed: bool,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() >= old_layout.size(),
                "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
            );
            match old_layout.size() {
                0 => self.alloc_impl(new_layout, zeroed),
                old_size if old_layout.align() == new_layout.align() => unsafe {
                    let new_size = new_layout.size();
                    hint::assert_unchecked(new_size >= old_layout.size());
                    let raw_ptr = imp::realloc_(ptr.as_ptr(), old_layout, new_size);
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    if zeroed {
                        raw_ptr.add(old_size).write_bytes(0, new_size - old_size);
                    }
                    Ok(ptr.cast_slice(new_size))
                },
                old_size => unsafe {
                    let new_ptr = self.alloc_impl(new_layout, zeroed)?;
                    ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_size);
                    Allocator::deallocate(self, ptr, old_layout);
                    Ok(new_ptr)
                },
            }
        }
    }
    unsafe impl Allocator for System {
        #[inline]
        fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            self.alloc_impl(layout, false)
        }
        #[inline]
        fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            self.alloc_impl(layout, true)
        }
        #[inline]
        unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
            if layout.size() != 0 {
                unsafe { imp::dealloc(ptr.as_ptr(), layout) }
            }
        }
        #[inline]
        unsafe fn grow(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { self.grow_impl(ptr, old_layout, new_layout, false) }
        }
        #[inline]
        unsafe fn grow_zeroed(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            unsafe { self.grow_impl(ptr, old_layout, new_layout, true) }
        }
        #[inline]
        unsafe fn shrink(
            &self,
            ptr: NonNull<u8>,
            old_layout: Layout,
            new_layout: Layout,
        ) -> Result<NonNull<[u8]>, AllocError> {
            debug_assert!(
                new_layout.size() <= old_layout.size(),
                "`new_layout.size()` must be smaller than or equal to `old_layout.size()`"
            );
            match new_layout.size() {
                0 => unsafe {
                    Allocator::deallocate(self, ptr, old_layout);
                    Ok(new_layout.dangling_ptr().cast_slice(0))
                },
                new_size if old_layout.align() == new_layout.align() => unsafe {
                    hint::assert_unchecked(new_size <= old_layout.size());
                    let raw_ptr = imp::realloc_(ptr.as_ptr(), old_layout, new_size);
                    let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                    Ok(ptr.cast_slice(new_size))
                },
                new_size => unsafe {
                    let new_ptr = Allocator::allocate(self, new_layout)?;
                    ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), new_size);
                    Allocator::deallocate(self, ptr, old_layout);
                    Ok(new_ptr)
                },
            }
        }
    }
}
