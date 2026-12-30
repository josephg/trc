// The bodies of the intrinsics that the real core only declares; `collect::intrinsics` takes them. The compiler adds
// this module when it compiles that core. Where a call becomes instructions, in intrin.rs, its body is for types that
// are not known there, and says the same for each type.
pub mod intrinsics_ {
    #![allow(warnings)]
    use crate::{
        any::TypeId,
        arch::asm,
        cell::UnsafeCell,
        cmp::Ordering as Order,
        ffi::{VaArgSafe, VaList},
        intrinsics::{
            read_via_copy, type_name,
            AtomicOrdering::{self, SeqCst},
        },
        marker::{DiscriminantKind, Tuple},
        mem::type_info::{
            Abi, Const, DynTrait, DynTraitPredicate, FnPtr, Generic, GenericType, Lifetime, Trait, Type, TypeKind,
        },
        mem::{ManuallyDrop as MD, MaybeUninit as MU},
        panic::Location,
        ptr::{self, Pointee},
        sync::atomic::{
            AtomicPtr, AtomicU32,
            Ordering::{AcqRel, Acquire, Relaxed, Release},
        },
    };

    /// `pattern_type!(T is LO..=HI)`, both as numbers without a sign; if `HI` is less, all but what is between. The
    /// layout knows it.
    #[lang = "pattern_type"]
    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct Is<T, const LO: u128, const HI: u128>(T);

    /// Ends the program without a word.
    pub fn stop() -> ! {
        loop {}
    }
    #[rustc_intrinsic]
    pub fn abort_immediate() -> ! {
        stop()
    }
    /// Nothing gets here: `-O` leaves out the way to it, which `TRAP` says with `x` 1.
    fn nowhere() -> ! {
        loop {}
    }
    #[rustc_intrinsic]
    pub const unsafe fn unreachable() -> ! {
        nowhere()
    }
    #[rustc_intrinsic]
    #[inline]
    pub fn breakpoint() {
        #[cfg(not(target_arch = "wasm32"))]
        unsafe {
            #[cfg(target_arch = "x86_64")]
            asm!("int3");
            #[cfg(target_arch = "aarch64")]
            asm!("brk #0xf000");
        }
        #[cfg(target_arch = "wasm32")]
        stop()
    }
    /// An error of the program, in the code of whoever calls this: of `Both`, a type and an intrinsic, this is not for
    /// that.
    #[rustc_intrinsic]
    fn unfit<Both>() -> bool;
    /// What `intrinsic` does for a type that it is not for.
    fn wrong<T, F>(_intrinsic: F) -> ! {
        if unfit::<(T, F)>() {
            nowhere()
        }
        stop()
    }
    /// Has each processor that the program is for AVX? It is an error of the program if one may not even have
    /// `cmpxchg16b`, for `intrinsic`. What asks has no code in the image of the library, which is for any processor.
    #[rustc_intrinsic]
    fn avx_or_cmpxchg16b<F>() -> bool;
    /// The code of `asm!`, and the block with what goes in and what comes out.
    #[rustc_intrinsic]
    pub unsafe fn asm_(block: *mut u8, code: *const u8);
    /// What `asm!` number `N` of the body stands for: a tuple of what goes in, and one of what comes out.
    #[rustc_intrinsic]
    pub unsafe fn assembly<const N: u32, I, O>(input: I) -> O;
    /// Is this a constant that is being computed?
    #[rustc_intrinsic]
    const fn in_const() -> bool;
    /// The discriminant of an enum with 64 bits, or 0.
    #[rustc_intrinsic]
    const fn number_of<T>(v: *const T) -> u64;
    #[rustc_intrinsic]
    #[track_caller]
    pub const fn const_eval_select<ARG: Tuple, F, G, RET>(arg: ARG, called_in_const: F, called_at_rt: G) -> RET
    where
        G: FnOnce<ARG, Output = RET>,
        F: FnOnce<ARG, Output = RET>,
    {
        if in_const() {
            called_in_const.call_once(arg)
        } else {
            called_at_rt.call_once(arg)
        }
    }

    // Memory.
    #[repr(C)]
    union Same<A, B> {
        a: MD<A>,
        b: MD<B>,
    }
    /// The first bytes of a value as another one.
    #[inline]
    const unsafe fn cut<A, B>(a: &A) -> B {
        read_via_copy(a as *const A as *const B)
    }
    use self::transmute as conv;
    #[rustc_intrinsic]
    pub const unsafe fn transmute<Src, Dst>(src: Src) -> Dst {
        MD::into_inner(Same::<Src, Dst> { a: MD::new(src) }.b)
    }
    #[rustc_intrinsic]
    pub const unsafe fn transmute_unchecked<Src, Dst>(src: Src) -> Dst {
        conv(src)
    }
    #[rustc_intrinsic]
    pub const fn forget<T: ?Sized>(x: T);
    /// Drops a value without a size that a fn has as its parameter, and that lies where the caller had it.
    #[lang = "held"]
    struct Held<T: ?Sized>(*mut T);
    impl<T: ?Sized> Drop for Held<T> {
        fn drop(&mut self) {
            unsafe { ptr::drop_in_place(self.0) }
        }
    }
    /// What is at `p` may be read and changed here, by nobody knows whom.
    #[rustc_intrinsic]
    const fn hide(p: *mut u8);
    #[rustc_intrinsic]
    #[inline]
    pub const fn black_box<T>(dummy: T) -> T {
        let mut d = MD::new(dummy);
        hide(&raw mut d as *mut u8);
        MD::into_inner(d)
    }
    trait Varg {
        const FLOAT: bool;
    }
    impl<T> Varg for T {
        default const FLOAT: bool = false;
    }
    impl Varg for f64 {
        const FLOAT: bool = true;
    }
    /// The next one behind the parameters of a variadic C fn. In constants each has 16 bytes.
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn va_arg<T: VaArgSafe>(ap: &mut VaList<'_>) -> T {
        let n = size_of::<T>();
        // Where that on the stack is. x86-64 has first how much of the registers has been taken: 6, then 8 of 16 bytes,
        // and behind it where they are.
        let at = ap as *mut VaList<'_> as *mut *const u8;
        #[cfg(target_arch = "x86_64")]
        let at = at.add(1);
        if in_const() {
            let p = *at;
            *at = p.add(16);
            return read_via_copy(p as *const T);
        }
        #[cfg(target_arch = "x86_64")]
        {
            let (taken, most, step) = if <T as Varg>::FLOAT {
                ((at as *mut u32).sub(1), 176, 16)
            } else {
                ((at as *mut u32).sub(2), 48, if n > 8 { n } else { 8 })
            };
            let o = *taken as usize;
            if o + step <= most {
                *taken = (o + step) as u32;
                return read_via_copy((*at.add(1)).add(o) as *const T);
            }
        }
        let word = if cfg!(target_arch = "wasm32") { 4 } else { 8 };
        let mut p = *at;
        if align_of::<T>() > word {
            p = p.wrapping_add((p as usize).wrapping_neg() & align_of::<T>() - 1);
        }
        *at = p.add(if n > word { n } else { word });
        read_via_copy(p as *const T)
    }
    #[rustc_intrinsic]
    pub fn rustc_peek<T>(x: T) -> T {
        x
    }
    #[rustc_intrinsic]
    pub const unsafe fn write_via_move<T>(ptr: *mut T, value: T) {
        *(ptr as *mut MD<T>) = conv(value);
    }
    /// Of alloc: `B` is the box.
    #[rustc_intrinsic]
    pub const fn write_box_via_move<B, T>(b: B, x: T) -> B {
        unsafe {
            write_via_move(cut::<B, *mut T>(&b), x);
        }
        b
    }
    #[rustc_intrinsic]
    pub const unsafe fn volatile_load<T>(src: *const T) -> T {
        read_via_copy(src)
    }
    #[rustc_intrinsic]
    pub const unsafe fn volatile_store<T>(dst: *mut T, val: T) {
        write_via_move(dst, val)
    }
    #[rustc_intrinsic]
    pub unsafe fn unaligned_volatile_load<T>(src: *const T) -> T {
        read_via_copy(src)
    }
    #[rustc_intrinsic]
    pub unsafe fn unaligned_volatile_store<T>(dst: *mut T, val: T) {
        write_via_move(dst, val)
    }
    #[rustc_intrinsic]
    pub unsafe fn nontemporal_store<T>(ptr: *mut T, val: T) {
        write_via_move(ptr, val)
    }
    #[rustc_intrinsic]
    pub unsafe fn volatile_copy_nonoverlapping_memory<T>(dst: *mut T, src: *const T, count: usize) {
        copy_nonoverlapping(src, dst, count)
    }
    #[rustc_intrinsic]
    pub unsafe fn volatile_copy_memory<T>(dst: *mut T, src: *const T, count: usize) {
        copy(src, dst, count)
    }
    #[rustc_intrinsic]
    pub const unsafe fn volatile_set_memory<T>(dst: *mut T, val: u8, count: usize) {
        write_bytes(dst, val, count)
    }
    #[repr(Rust, packed)]
    struct Loose<T>(T);
    /// Bytes in a running program: libc has the fns for it. What a constant copies are values, as there may be
    /// addresses in them.
    #[cfg(not(target_family = "wasm"))]
    mod bytes {
        unsafe extern "C" {
            pub fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8;
            pub fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8;
            pub fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
        }
    }
    /// The optimiser calls these before a loop `while i < n { d[i] = s[i]; i += 1 }` (or `= val` of equal bytes), whose
    /// elements have `z` bytes and whose checks of bounds hold below `lim` (and `lim2`): they do what they can of it at
    /// once and return where the loop goes on. Upwards, one after the other, is the same as `memmove` unless `d` starts
    /// within what is read: then the start repeats.
    #[cfg(not(target_family = "wasm"))]
    mod loops {
        use super::bytes;
        unsafe fn copy_up(d: *mut u8, s: *const u8, i: usize, n: usize, lim: usize, z: usize) -> usize {
            let m = if lim < n { lim } else { n };
            if m <= i {
                return i;
            }
            let (to, from, k) = (d.wrapping_add(i * z), s.wrapping_add(i * z), (m - i) * z);
            if (to as usize).wrapping_sub(from as usize) < k {
                return i;
            }
            bytes::memmove(to, from, k);
            m
        }
        unsafe fn copy_up2(d: *mut u8, s: *const u8, i: usize, n: usize, lim: usize, z: usize, lim2: usize) -> usize {
            copy_up(d, s, i, n, if lim2 < lim { lim2 } else { lim }, z)
        }
        unsafe fn fill_up(d: *mut u8, val: u8, i: usize, n: usize, lim: usize, z: usize) -> usize {
            let m = if lim < n { lim } else { n };
            if m <= i {
                return i;
            }
            bytes::memset(d.wrapping_add(i * z), val as i32, (m - i) * z);
            m
        }
    }
    #[cfg(not(target_family = "wasm"))]
    #[inline]
    unsafe fn ahead(s: *const u8, d: *mut u8, n: usize) {
        bytes::memmove(d, s, n);
    }
    #[cfg(target_family = "wasm")]
    mod bytes {
        unsafe extern "C" {
            pub fn __memory_copy(d: *mut u8, s: *const u8, n: usize);
            pub fn __memory_fill(d: *mut u8, v: i32, n: usize);
        }
    }
    #[cfg(target_family = "wasm")]
    #[inline]
    unsafe fn ahead(s: *const u8, d: *mut u8, n: usize) {
        bytes::__memory_copy(d, s, n);
    }
    #[rustc_intrinsic]
    pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
        // Mostly it is one value.
        if !in_const() {
            if count == 1 {
                *(dst as *mut MU<T>) = read_via_copy(src as *const MU<T>);
            } else {
                ahead(src as *const u8, dst as *mut u8, count * size_of::<T>());
            }
            return;
        }
        // Bytes may be those of addresses, which are read as a whole.
        if size_of::<T>() == 1 {
            let (s, d, mut i) = (src as *const u8, dst as *mut u8, 0);
            while i < count {
                if count - i >= size_of::<usize>() {
                    write_via_move(
                        d.wrapping_add(i) as *mut Loose<MU<usize>>,
                        read_via_copy(s.wrapping_add(i) as *const Loose<MU<usize>>),
                    );
                    i += size_of::<usize>();
                } else {
                    *(d.wrapping_add(i) as *mut MU<u8>) = read_via_copy(s.wrapping_add(i) as *const MU<u8>);
                    i += 1;
                }
            }
            return;
        }
        let mut i = 0;
        while i < count {
            *(dst.wrapping_add(i) as *mut MU<T>) = read_via_copy(src.wrapping_add(i) as *const MU<T>);
            i += 1;
        }
    }
    #[rustc_intrinsic]
    pub const unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) {
        if !in_const() {
            if count == 1 {
                *(dst as *mut MU<T>) = read_via_copy(src as *const MU<T>);
                return;
            }
            return ahead(src as *const u8, dst as *mut u8, count * size_of::<T>());
        }
        if (dst as *const T) < src {
            let mut i = 0;
            while i < count {
                *(dst.wrapping_add(i) as *mut MU<T>) = read_via_copy(src.wrapping_add(i) as *const MU<T>);
                i += 1;
            }
            return;
        }
        let mut i = count;
        while i > 0 {
            i -= 1;
            *(dst.wrapping_add(i) as *mut MU<T>) = read_via_copy(src.wrapping_add(i) as *const MU<T>);
        }
    }
    #[rustc_intrinsic]
    pub const unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
        let (d, n) = (dst as *mut u8, count * size_of::<T>());
        #[cfg(not(target_family = "wasm"))]
        if !in_const() {
            bytes::memset(d, val as i32, n);
            return;
        }
        #[cfg(target_family = "wasm")]
        if !in_const() {
            bytes::__memory_fill(d, val as i32, n);
            return;
        }
        let mut i = 0;
        while i < n {
            *d.wrapping_add(i) = val;
            i += 1;
        }
    }
    #[rustc_intrinsic]
    pub const unsafe fn compare_bytes(left: *const u8, right: *const u8, bytes: usize) -> i32 {
        #[cfg(not(target_family = "wasm"))]
        if !in_const() {
            return bytes::memcmp(left, right, bytes);
        }
        #[cfg(target_family = "wasm")]
        if !in_const() {
            return compare(left, right, bytes);
        }
        let mut i = 0;
        while i < bytes {
            let (x, y) = (*left.wrapping_add(i), *right.wrapping_add(i));
            if x != y {
                return x as i32 - y as i32;
            }
            i += 1;
        }
        0
    }
    #[cfg(target_family = "wasm")]
    #[inline(never)]
    unsafe fn compare(left: *const u8, right: *const u8, bytes: usize) -> i32 {
        let mut i = 0;
        while i + 8 <= bytes
            && read_via_copy(left.wrapping_add(i) as *const u64) == read_via_copy(right.wrapping_add(i) as *const u64)
        {
            i += 8;
        }
        while i < bytes {
            let (x, y) = (*left.wrapping_add(i), *right.wrapping_add(i));
            if x != y {
                return x as i32 - y as i32;
            }
            i += 1;
        }
        0
    }
    #[rustc_intrinsic]
    pub const unsafe fn raw_eq<T>(a: &T, b: &T) -> bool {
        compare_bytes(a as *const T as *const u8, b as *const T as *const u8, size_of::<T>()) == 0
    }

    // Pointers.
    /// What a pointer points to.
    trait Points {
        type To: ?Sized;
    }
    impl<T: ?Sized> Points for &T {
        type To = T;
    }
    impl<T: ?Sized> Points for &mut T {
        type To = T;
    }
    impl<T: ?Sized> Points for *const T {
        type To = T;
    }
    impl<T: ?Sized> Points for *mut T {
        type To = T;
    }
    #[repr(C)]
    struct Fat<D, M> {
        d: D,
        m: M,
    }
    #[rustc_intrinsic]
    pub const unsafe fn offset<Ptr: Points, Delta>(dst: Ptr, offset: Delta) -> Ptr {
        conv(arith_offset(
            cut::<Ptr, *const u8>(&dst),
            cut::<Delta, isize>(&offset).wrapping_mul(size_of_val(cut::<Ptr, *const Ptr::To>(&dst)) as isize),
        ))
    }
    #[rustc_intrinsic]
    pub const unsafe fn arith_offset<T>(dst: *const T, offset: isize) -> *const T {
        arith_offset(dst, offset)
    }
    #[rustc_intrinsic]
    pub const unsafe fn slice_get_unchecked<ItemPtr: Points<To = T>, SlicePtr, T>(
        slice_ptr: SlicePtr,
        index: usize,
    ) -> ItemPtr {
        let p = cut::<SlicePtr, *const T>(&slice_ptr);
        let _ = conv::<SlicePtr, MD<SlicePtr>>(slice_ptr);
        conv(arith_offset(p, index as isize))
    }
    #[rustc_intrinsic]
    pub fn ptr_mask<T>(ptr: *const T, mask: usize) -> *const T {
        (ptr as usize & mask) as *const T
    }
    #[rustc_intrinsic]
    pub const unsafe fn ptr_offset_from<T>(ptr: *const T, base: *const T) -> isize {
        conv::<_, isize>(ptr).wrapping_sub(conv(base)) / size_of::<T>() as isize
    }
    #[rustc_intrinsic]
    pub const unsafe fn ptr_offset_from_unsigned<T>(ptr: *const T, base: *const T) -> usize {
        unchecked_div(conv::<_, usize>(ptr).wrapping_sub(conv(base)), size_of::<T>())
    }
    #[rustc_intrinsic]
    pub const fn ptr_metadata<P: Pointee<Metadata = M> + ?Sized, M>(ptr: *const P) -> M {
        unsafe { read_via_copy(&raw const (*(&raw const ptr as *const Fat<*const (), M>)).m) }
    }
    #[rustc_intrinsic]
    pub const fn aggregate_raw_ptr<P, D, M>(data: D, meta: M) -> P {
        unsafe { conv(Fat { d: data, m: meta }) }
    }
    #[rustc_intrinsic]
    pub unsafe fn vtable_size(ptr: *const ()) -> usize {
        *(ptr as *const usize).wrapping_add(1)
    }
    #[rustc_intrinsic]
    pub unsafe fn vtable_align(ptr: *const ()) -> usize {
        *(ptr as *const usize).wrapping_add(2)
    }

    // Types.
    #[rustc_intrinsic]
    pub const fn size_of<T>() -> usize {
        size_of::<T>()
    }
    #[rustc_intrinsic]
    pub const fn align_of<T>() -> usize {
        align_of::<T>()
    }
    #[rustc_intrinsic]
    pub const fn needs_drop<T: ?Sized>() -> bool {
        needs_drop::<T>()
    }
    #[rustc_intrinsic]
    pub const unsafe fn size_of_val<T: ?Sized>(ptr: *const T) -> usize {
        size_of_val(ptr)
    }
    #[rustc_intrinsic]
    pub const unsafe fn align_of_val<T: ?Sized>(ptr: *const T) -> usize {
        align_of_val(ptr)
    }
    #[rustc_intrinsic]
    pub const fn assert_inhabited<T>() {}
    #[rustc_intrinsic]
    pub const fn assert_zero_valid<T>() {}
    #[rustc_intrinsic]
    pub const fn assert_mem_uninitialized_valid<T>() {}
    #[rustc_intrinsic]
    pub const fn type_id_eq(a: crate::any::TypeId, b: crate::any::TypeId) -> bool {
        a.data[0] == b.data[0]
    }
    #[rustc_intrinsic]
    pub const fn type_id<T: ?Sized>() -> crate::any::TypeId {
        crate::any::TypeId { data: [type_name::<T>() as *const str as *const (); 16 / size_of::<*const ()>()] }
    }

    // What constants ask about the type that an id names: reflect.rs says what the numbers are. `ceval` answers instead
    // of these bodies.
    const fn type_about(id: *const (), what: usize, i: usize, j: usize) -> isize {
        -1
    }
    /// A type, or null.
    const fn type_part(id: *const (), what: usize, i: usize, j: usize) -> *const () {
        ptr::null()
    }
    const fn type_text(id: *const (), what: usize, i: usize, j: usize) -> *const u8 {
        ptr::null()
    }
    const fn type_text_len(id: *const (), what: usize, i: usize, j: usize) -> usize {
        0
    }
    const fn id_of(name: *const ()) -> TypeId {
        TypeId { data: [name; 16 / size_of::<*const ()>()] }
    }
    const fn some_id(name: *const ()) -> Option<TypeId> {
        if name.is_null() {
            None
        } else {
            Some(id_of(name))
        }
    }
    const fn text_of(id: TypeId, what: usize, i: usize) -> &'static str {
        let (at, len) = (type_text(id.data[0], what, i, 0), type_text_len(id.data[0], what, i, 0));
        unsafe { crate::str::from_utf8_unchecked(crate::slice::from_raw_parts(at, len)) }
    }
    /// Room for so many in a constant, and then the list of them.
    const fn room<T>(n: usize) -> *mut T {
        unsafe { crate::intrinsics::const_allocate(n * size_of::<T>(), align_of::<T>()) as *mut T }
    }
    const fn full<T>(at: *mut T, n: usize) -> &'static [T] {
        unsafe { crate::slice::from_raw_parts(crate::intrinsics::const_make_global(at as *mut u8) as *const T, n) }
    }
    /// Null if the type does not implement the trait whatever its lifetimes are.
    const fn type_vtable(id: *const (), of: *const ()) -> *const () {
        ptr::null()
    }
    #[rustc_intrinsic]
    pub const fn type_id_size_of(id: TypeId) -> Option<usize> {
        let n = type_about(id.data[0], 0, 0, 0);
        if n < 0 {
            None
        } else {
            Some(n as usize)
        }
    }
    #[rustc_intrinsic]
    pub const fn type_id_vtable(id: TypeId, of: TypeId) -> Option<ptr::DynMetadata<*const ()>> {
        let v = type_vtable(id.data[0], of.data[0]);
        if v.is_null() {
            None
        } else {
            Some(unsafe { cut(&v) })
        }
    }
    #[rustc_intrinsic]
    pub const fn type_id_type_of(id: TypeId) -> Type {
        let id = id.data[0];
        Type {
            kind: match type_about(id, 1, 0, 0) {
                0 => TypeKind::Tuple,
                1 => TypeKind::Array,
                2 => TypeKind::Slice,
                4 => TypeKind::Struct,
                5 => TypeKind::Enum,
                6 => TypeKind::Union,
                7 => TypeKind::Bool,
                8 => TypeKind::Char,
                9 => TypeKind::Int,
                10 => TypeKind::Float,
                11 => TypeKind::Str(crate::mem::type_info::Str {}),
                12 => TypeKind::Reference,
                13 => TypeKind::Pointer,
                14 => TypeKind::FnPtr,
                3 => {
                    let n = type_about(id, 2, 0, 0) as usize;
                    let p = room::<DynTraitPredicate>(n);
                    let mut i = 0;
                    while i < n {
                        let trait_ty =
                            Trait { ty: id_of(type_part(id, 0, i, 0)), is_auto: type_about(id, 3, i, 0) != 0 };
                        unsafe { p.add(i).write(DynTraitPredicate { trait_ty }) };
                        i += 1;
                    }
                    TypeKind::DynTrait(DynTrait { predicates: full(p, n) })
                }
                _ => TypeKind::Other,
            },
        }
    }
    #[rustc_intrinsic]
    pub const fn type_id_is_signed(id: TypeId) -> bool {
        type_about(id.data[0], 4, 0, 0) != 0
    }
    #[rustc_intrinsic]
    pub const fn type_id_array_len(id: TypeId) -> usize {
        type_about(id.data[0], 5, 0, 0) as usize
    }
    #[rustc_intrinsic]
    pub const fn type_id_variants(id: TypeId) -> usize {
        type_about(id.data[0], 6, 0, 0) as usize
    }
    #[rustc_intrinsic]
    pub const fn type_id_non_exhaustive(id: TypeId) -> bool {
        type_about(id.data[0], 7, 0, 0) != 0
    }
    #[rustc_intrinsic]
    pub const fn type_id_variant_non_exhaustive(id: TypeId, variant: usize) -> bool {
        type_about(id.data[0], 8, variant, 0) != 0
    }
    #[rustc_intrinsic]
    pub const fn type_id_points_mutably(id: TypeId) -> bool {
        type_about(id.data[0], 9, 0, 0) != 0
    }
    #[rustc_intrinsic]
    pub const fn type_id_fields(id: TypeId, variant: usize) -> usize {
        type_about(id.data[0], 10, variant, 0) as usize
    }
    #[rustc_intrinsic]
    pub const fn type_id_element_ty(id: TypeId) -> Option<TypeId> {
        some_id(type_part(id.data[0], 1, 0, 0))
    }
    #[rustc_intrinsic]
    pub const fn type_id_points_to(id: TypeId) -> Option<TypeId> {
        some_id(type_part(id.data[0], 2, 0, 0))
    }
    #[rustc_intrinsic]
    pub const fn type_id_variant_name(id: TypeId, variant: usize) -> &'static str {
        text_of(id, 0, variant)
    }
    #[rustc_intrinsic]
    pub const fn type_id_generics(id: TypeId) -> &'static [Generic] {
        let id = id.data[0];
        let n = type_about(id, 11, 0, 0) as usize;
        let p = room::<Generic>(n);
        let mut i = 0;
        while i < n {
            let one = match type_about(id, 12, i, 0) {
                0 => Generic::Lifetime(Lifetime {}),
                1 => Generic::Type(GenericType { ty: id_of(type_part(id, 3, i, 0)) }),
                _ => Generic::Const(Const { ty: id_of(type_part(id, 3, i, 0)) }),
            };
            unsafe { p.add(i).write(one) };
            i += 1;
        }
        full(p, n)
    }
    #[rustc_intrinsic]
    pub const fn type_id_function_ptr(id: TypeId) -> Option<FnPtr> {
        let whole = id;
        let id = id.data[0];
        let output = type_part(id, 5, 0, 0);
        if output.is_null() {
            return None;
        }
        let n = type_about(id, 15, 0, 0) as usize;
        let p = room::<TypeId>(n);
        let mut i = 0;
        while i < n {
            unsafe { p.add(i).write(id_of(type_part(id, 4, i, 0))) };
            i += 1;
        }
        Some(FnPtr {
            is_unsafe: type_about(id, 13, 0, 0) != 0,
            abi: match type_about(id, 14, 0, 0) {
                0 => Abi::ExternRust,
                1 => Abi::ExternC,
                _ => Abi::Named(text_of(whole, 2, 0)),
            },
            inputs: full(p, n),
            output: id_of(output),
            variadic: type_about(id, 16, 0, 0) != 0,
            is_splatted: false,
            splatted_index: 0,
        })
    }
    #[rustc_intrinsic]
    pub const fn type_id_field_representing_type(id: TypeId, variant: usize, field: usize) -> TypeId {
        id_of(type_part(id.data[0], 6, variant, field))
    }
    #[rustc_intrinsic]
    pub const fn field_representing_type_actual_type_id(id: TypeId) -> TypeId {
        id_of(type_part(id.data[0], 7, 0, 0))
    }
    #[rustc_intrinsic]
    pub const fn field_representing_type_name(id: TypeId) -> &'static str {
        text_of(id, 1, 0)
    }
    #[rustc_intrinsic]
    pub const fn field_representing_type_offset(id: TypeId) -> usize {
        type_about(id.data[0], 17, 0, 0) as usize
    }
    #[rustc_intrinsic]
    pub const fn field_offset<F: crate::field::Field>() -> usize {
        field_representing_type_offset(type_id::<F>())
    }
    #[rustc_intrinsic]
    pub const fn discriminant_value<T>(v: &T) -> <T as DiscriminantKind>::Discriminant {
        let n = number_of(v);
        unsafe {
            match size_of::<<T as DiscriminantKind>::Discriminant>() {
                1 => cut(&(n as u8)),
                2 => cut(&(n as u16)),
                4 => cut(&(n as u32)),
                8 => cut(&n),
                _ => cut(&(n as i64 as i128)),
            }
        }
    }

    /// The linker makes it, but not for wasm: there a panic is the end.
    unsafe fn attempt(f: unsafe fn(*mut u8), data: *mut u8, caught: unsafe fn(*mut u8, *mut u8)) -> bool {
        f(data);
        false
    }
    #[rustc_intrinsic]
    pub unsafe fn catch_unwind<Data>(
        try_fn: unsafe fn(*mut Data),
        data: *mut Data,
        catch_fn: unsafe fn(*mut Data, *mut u8),
    ) -> bool {
        attempt(conv(try_fn), data as *mut u8, conv(catch_fn))
    }

    /// The place of a field of type `T` is wanted, an extern type, or of the last field of a `T`, which ends in one.
    fn no_offset<T: crate::marker::PointeeSized>() {
        crate::panicking::panic_nounwind_fmt(
            format_args!(
                "attempted to compute the size or alignment of extern type `{}`",
                type_name::<T>().split_once("::").map_or("", |x| x.1)
            ),
            false,
        )
    }

    // Places.
    /// A place that `caller_location` was asked for: these stay.
    #[cfg(not(target_family = "wasm"))]
    struct Known {
        /// 0: nothing is here, 1: it is being written, 2: done.
        state: AtomicU32,
        at: UnsafeCell<MU<Place>>,
    }
    #[cfg(not(target_family = "wasm"))]
    unsafe impl Sync for Known {}
    /// As many as there is room for before memory is asked for. The next list has room for four times as many, and so
    /// on.
    #[cfg(not(target_family = "wasm"))]
    const PLACES: usize = 4096;
    #[cfg(not(target_family = "wasm"))]
    static KNOWN: [Known; PLACES] =
        [const { Known { state: AtomicU32::new(0), at: UnsafeCell::new(MU::uninit()) } }; PLACES];
    /// The lists behind `KNOWN`, null as long as there is none. All of them have room for more places than a program
    /// can have.
    #[cfg(not(target_family = "wasm"))]
    static MORE: [AtomicPtr<Known>; 12] = [const { AtomicPtr::new(ptr::null_mut()) }; 12];
    /// As `rt_report` writes it.
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct Place {
        file: &'static str,
        line: u32,
        col: u32,
    }
    /// The place of the caller of the fn that calls this, which is `track_caller`; without `out` the beginning of the
    /// message of a panic there is printed.
    #[cfg(not(target_family = "wasm"))]
    unsafe fn locate(out: *mut Place) {}
    /// Its body is only for callers that are `track_caller`.
    #[cfg(not(target_family = "wasm"))]
    #[track_caller]
    pub fn caller_location() -> &'static Location<'static> {
        let mut l = Place { file: "<unknown>", line: 0, col: 0 };
        unsafe {
            locate(&mut l);
        }
        known(l)
    }
    /// On wasm there is data for each, and `at` is where that is.
    #[cfg(target_family = "wasm")]
    unsafe fn locate(at: *mut *const Place) {}
    #[cfg(target_family = "wasm")]
    #[track_caller]
    pub fn caller_location() -> &'static Location<'static> {
        static NONE: Place = Place { file: "<unknown>", line: 0, col: 0 };
        let mut at = &raw const NONE;
        unsafe {
            locate(&mut at);
            &*(at as *const Location<'static>)
        }
    }
    /// The one that is equal to `l` and stays. It is in the first list that has it, or a free slot, among the few where
    /// its hash leads: so all threads find the same.
    #[cfg(not(target_family = "wasm"))]
    fn known(l: Place) -> &'static Location<'static> {
        const NEAR: usize = 16;
        let hash = (l.file.as_ptr() as u64 ^ (l.line as u64) << 32 ^ l.col as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let (mut list, mut n) = (&raw const KNOWN as *const Known, PLACES);
        for more in &MORE {
            let mut i = (hash >> 32) as usize;
            for _ in 0..NEAR {
                i = (i + 1) % n;
                // SAFETY: a list has `n` slots. Only who has made the state 1 writes one, and nobody after it is 2.
                unsafe {
                    let slot = &*list.add(i);
                    let place = slot.at.get() as *mut Place;
                    if slot.state.compare_exchange(0, 1, Acquire, Acquire).is_ok() {
                        place.write(l);
                        slot.state.store(2, Release);
                        return &*(place as *const Location<'static>);
                    }
                    while slot.state.load(Acquire) != 2 {
                        crate::hint::spin_loop();
                    }
                    let there = &*place;
                    if ptr::eq(there.file, l.file) && there.line == l.line && there.col == l.col {
                        return &*(place as *const Location<'static>);
                    }
                }
            }
            n *= 4;
            list = next_list(more, n);
        }
        stop()
    }
    /// What `more` has, which gets a list of `n` empty slots if there is none. `core` has no allocator.
    #[cfg(not(target_family = "wasm"))]
    #[cold]
    fn next_list(more: &AtomicPtr<Known>, n: usize) -> *const Known {
        unsafe extern "C" {
            fn mmap(at: *mut u8, bytes: usize, access: i32, flags: i32, file: i32, from: i64) -> *mut u8;
            fn munmap(at: *mut u8, bytes: usize) -> i32;
        }
        let there = more.load(Acquire);
        if !there.is_null() {
            return there;
        }
        // Private memory of no file, to read and write.
        let flags = if cfg!(target_os = "linux") { 0x22 } else { 0x1002 };
        let bytes = n * size_of::<Known>();
        // SAFETY: new memory, all 0: empty slots.
        let new = unsafe { mmap(ptr::null_mut(), bytes, 3, flags, -1, 0) };
        if new as isize == -1 {
            // To say so asks for the place of a caller again.
            stop()
        }
        match more.compare_exchange(ptr::null_mut(), new as *mut Known, AcqRel, Acquire) {
            Ok(_) => new as *mut Known,
            Err(there) => {
                // SAFETY: nobody else has seen it.
                unsafe { munmap(new, bytes) };
                there
            }
        }
    }

    /// A panic that the compiler wrote: of an index, of arithmetic, or whose message is a text.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) mod imp {
        use super::*;
        use crate::{fmt::Arguments, panic::PanicInfo};
        unsafe extern "C" {
            pub(crate) fn _Unwind_GetLanguageSpecificData(c: *mut u8) -> *const u8;
            pub(crate) fn _Unwind_GetRegionStart(c: *mut u8) -> usize;
            pub(crate) fn _Unwind_GetIP(c: *mut u8) -> usize;
            pub(crate) fn _Unwind_GetCFA(c: *mut u8) -> usize;
            pub(crate) fn _Unwind_GetGR(c: *mut u8, r: i32) -> usize;
            pub(crate) fn _Unwind_SetGR(c: *mut u8, r: i32, v: usize);
            pub(crate) fn _Unwind_SetIP(c: *mut u8, v: usize);
        }
        unsafe extern "Rust" {
            fn panic_impl(pi: &PanicInfo<'_>) -> !;
        }
        /// As the lang items `panic_cannot_unwind` and `panic_in_cleanup`.
        pub(crate) fn stuck(c: bool) -> ! {
            use crate::panicking::*;
            if c {
                panic_nounwind("panic in a function that cannot unwind")
            } else {
                panic_nounwind_nobacktrace("panic in a destructor during cleanup")
            }
        }
        /// `lang_start` catches what `main` lets out; without std nothing does.
        unsafe fn __unwind_main(e: *mut u8) {
            stop()
        }
        /// `rt_report` has found the place and the text, `len` bytes that are always the same if `text` is not null;
        /// `fixed`: 1 if also what it has said is always the same, 2 more if nobody can catch it.
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Found {
            at: Place,
            text: *const u8,
            len: usize,
            fixed: usize,
        }
        /// More than that is cut off.
        const TEXT: usize = 4096;
        static BUSY: AtomicU32 = AtomicU32::new(0);
        static mut SAID: [u8; TEXT] = [0; TEXT];
        static mut LEN: usize = 0;
        static mut FOUND: Option<Found> = None;
        /// Called by `rt_report`: with 0 first, then with 2 and parts of the message, then with -1 and a `Found`. From
        /// the first on until `__unwind_start` others wait.
        unsafe extern "C" fn __unwind_said(f: i32, p: *const u8, n: usize) -> isize {
            if f == 0 {
                while BUSY.compare_exchange(0, 1, Acquire, Relaxed).is_err() {}
                LEN = 0;
            } else if f < 0 {
                FOUND = Some(*(p as *const Found));
            } else {
                let n = if n > TEXT - LEN { TEXT - LEN } else { n };
                ahead(p, (&raw mut SAID as *mut u8).wrapping_add(LEN), n);
                LEN += n;
            }
            n as isize
        }
        unsafe fn text<'a>(p: *const u8, n: usize) -> &'a str {
            conv::<Fat<*const u8, usize>, &'a str>(Fat { d: p, m: n })
        }
        /// What a check that has failed goes on with.
        fn __unwind_start() -> ! {
            unsafe {
                // Without messages in the program there is nothing to say.
                let Some(f) = FOUND else {
                    panic_impl(&PanicInfo::new(&Arguments::from_str("explicit panic"), Location::caller(), true, false))
                };
                FOUND = None;
                let mut own = [0u8; TEXT];
                let mut n = LEN;
                ahead(&raw const SAID as *const u8, &raw mut own as *mut u8, n);
                // A character that was cut.
                if n == TEXT {
                    while n > 0 && own[n - 1] >> 6 == 2 {
                        n -= 1;
                    }
                    if n > 0 && own[n - 1] > 127 {
                        n -= 1;
                    }
                }
                let said = text(&raw const own as *const u8, n);
                let fixed = (f.fixed & 1 != 0).then(|| text(f.text, f.len));
                BUSY.store(0, Release);
                let at = known(f.at);
                match fixed {
                    Some(t) => panic_impl(&PanicInfo::new(&Arguments::from_str(t), at, f.fixed & 2 == 0, false)),
                    None => panic_impl(&PanicInfo::new(&crate::format_args!("{}", said), at, f.fixed & 2 == 0, false)),
                }
            }
        }
    }

    /// The same for wasm, where the runtime of the program has made the text (wasmrt.rs). Without messages in the
    /// program `p` is null.
    #[cfg(target_family = "wasm")]
    mod said {
        use super::*;
        use crate::{fmt::Arguments, panic::PanicInfo};
        unsafe extern "Rust" {
            fn panic_impl(pi: &PanicInfo<'_>) -> !;
        }
        #[unsafe(no_mangle)]
        unsafe extern "C" fn __derust_said(at: *const Place, p: *const u8, n: usize, how: i32) -> ! {
            unsafe {
                if p.is_null() {
                    panic_impl(&PanicInfo::new(&Arguments::from_str("explicit panic"), Location::caller(), true, false))
                }
                let (at, s) = (
                    &*(at as *const Location<'static>),
                    conv::<Fat<*const u8, usize>, &'static str>(Fat { d: p, m: n }),
                );
                if how & 1 != 0 {
                    panic_impl(&PanicInfo::new(&Arguments::from_str(s), at, how & 2 == 0, false))
                }
                panic_impl(&PanicInfo::new(&crate::format_args!("{}", s), at, how & 2 == 0, false))
            }
        }
    }

    // Integers: which one it is only a trait can say that all types have, and of which only that for integers is worth
    // anything.
    macro_rules! ops { ($($n:ident($($a:ident)*) $r:ty, $of:ident;)*) => {
    trait Num: Copy {
        $( fn $n($($a: Self),*) -> $r; )*
        fn shl(x: Self, n: u32) -> Self;
        fn shr(x: Self, n: u32) -> Self;
        fn int(x: Self) -> u32;
    }
    impl<T: Copy> Num for T {
        $( default fn $n($($a: T),*) -> $r { wrong::<T, _>($of::<T>) } )*
        default fn shl(x: T, n: u32) -> T { wrong::<T, _>(unchecked_shl::<T, u32>) }
        default fn shr(x: T, n: u32) -> T { wrong::<T, _>(unchecked_shr::<T, u32>) }
        default fn int(x: T) -> u32 { wrong::<T, _>(unchecked_shl::<u32, T>) }
    }
} }
    ops! {
        ctpop(x) u32, ctpop;
        ctlz(x) u32, ctlz;
        cttz(x) u32, cttz;
        bswap(x) Self, bswap;
        bitreverse(x) Self, bitreverse;
        cmp(x y) Order, three_way_compare;
        oadd(x y) (Self, bool), add_with_overflow;
        osub(x y) (Self, bool), sub_with_overflow;
        omul(x y) (Self, bool), mul_with_overflow;
        wadd(x y) Self, wrapping_add;
        wsub(x y) Self, wrapping_sub;
        wmul(x y) Self, wrapping_mul;
        sadd(x y) Self, saturating_add;
        ssub(x y) Self, saturating_sub;
        div(x y) Self, unchecked_div;
        rem(x y) Self, unchecked_rem;
    }
    macro_rules! plain {
        ($t:ident) => {
            #[inline]
            fn wadd(x: $t, y: $t) -> $t {
                wrapping_add(x, y)
            }
            #[inline]
            fn wsub(x: $t, y: $t) -> $t {
                wrapping_sub(x, y)
            }
            #[inline]
            fn wmul(x: $t, y: $t) -> $t {
                wrapping_mul(x, y)
            }
            #[inline]
            fn div(x: $t, y: $t) -> $t {
                x / y
            }
            #[inline]
            fn rem(x: $t, y: $t) -> $t {
                x % y
            }
            #[inline]
            fn shl(x: $t, n: u32) -> $t {
                x << n
            }
            #[inline]
            fn shr(x: $t, n: u32) -> $t {
                x >> n
            }
            #[inline]
            fn int(x: $t) -> u32 {
                x as u32
            }
            fn sadd(x: $t, y: $t) -> $t {
                let (r, o) = add_with_overflow(x, y);
                if !o {
                    r
                } else if $t::MIN != 0 && y < (0 as $t) {
                    $t::MIN
                } else {
                    $t::MAX
                }
            }
            fn ssub(x: $t, y: $t) -> $t {
                let (r, o) = sub_with_overflow(x, y);
                if !o {
                    r
                } else if $t::MIN != 0 && y < (0 as $t) {
                    $t::MAX
                } else {
                    $t::MIN
                }
            }
        };
    }
    macro_rules! small { ($($t:ident)*) => { $( impl Num for $t {
    plain! { $t }
    // The optimiser knows this form: `Inl::ordering`.
    #[inline] fn cmp(x: $t, y: $t) -> Order { unsafe { conv(wrapping_sub((x > y) as i8, (x < y) as i8)) } }
    #[inline] fn ctpop(x: $t) -> u32 { ctpop(x) }
    #[inline] fn ctlz(x: $t) -> u32 { ctlz(x) }
    #[inline] fn cttz(x: $t) -> u32 { cttz(x) }
    #[inline] fn bswap(x: $t) -> $t { bswap(x) }
    #[inline] fn bitreverse(x: $t) -> $t { bitreverse(x) }
    #[inline] fn oadd(x: $t, y: $t) -> ($t, bool) { add_with_overflow(x, y) }
    #[inline] fn osub(x: $t, y: $t) -> ($t, bool) { sub_with_overflow(x, y) }
    #[inline] fn omul(x: $t, y: $t) -> ($t, bool) { mul_with_overflow(x, y) }
} )* } }
    small! { i8 i16 i32 i64 isize u8 u16 u32 u64 usize }
    macro_rules! wide {
        ($t:ident $x:ident $y:ident $r:ident $add:expr, $sub:expr, $mul:expr) => {
            impl Num for $t {
                plain! { $t }
                #[inline]
                fn cmp(x: $t, y: $t) -> Order {
                    if x < y {
                        Order::Less
                    } else if x == y {
                        Order::Equal
                    } else {
                        Order::Greater
                    }
                }
                fn ctpop(x: $t) -> u32 {
                    ctpop(x as u64) + ctpop((x as u128 >> 64) as u64)
                }
                fn ctlz(x: $t) -> u32 {
                    let h = (x as u128 >> 64) as u64;
                    if h != 0 {
                        ctlz(h)
                    } else {
                        64 + ctlz(x as u64)
                    }
                }
                fn cttz(x: $t) -> u32 {
                    let l = x as u64;
                    if l != 0 {
                        cttz(l)
                    } else {
                        64 + cttz((x as u128 >> 64) as u64)
                    }
                }
                fn bswap(x: $t) -> $t {
                    ((bswap(x as u64) as u128) << 64 | bswap((x as u128 >> 64) as u64) as u128) as $t
                }
                fn bitreverse(x: $t) -> $t {
                    ((bitreverse(x as u64) as u128) << 64 | bitreverse((x as u128 >> 64) as u64) as u128) as $t
                }
                fn oadd($x: $t, $y: $t) -> ($t, bool) {
                    let $r = wrapping_add($x, $y);
                    ($r, $add)
                }
                fn osub($x: $t, $y: $t) -> ($t, bool) {
                    let $r = wrapping_sub($x, $y);
                    ($r, $sub)
                }
                fn omul($x: $t, $y: $t) -> ($t, bool) {
                    let $r = wrapping_mul($x, $y);
                    ($r, $mul)
                }
            }
        };
    }
    impl Num for char {
        #[inline]
        fn cmp(x: char, y: char) -> Order {
            Num::cmp(x as u32, y as u32)
        }
    }
    impl Num for bool {
        #[inline]
        fn cmp(x: bool, y: bool) -> Order {
            Num::cmp(x as u8, y as u8)
        }
    }
    wide! { u128 x y r r < x, x < y, (x | y) >> 64 != 0 && x != 0 && r / x != y }
    wide! {
        i128 x y r (x ^ r) & (y ^ r) < 0, (x ^ y) & (x ^ r) < 0, if x == -1 {
            y == i128::MIN
        } else {
            x != 0 && r / x != y
        }
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn ctpop<T: Copy>(x: T) -> u32 {
        Num::ctpop(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn ctlz<T: Copy>(x: T) -> u32 {
        Num::ctlz(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn ctlz_nonzero<T: Copy>(x: T) -> u32 {
        Num::ctlz(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn cttz<T: Copy>(x: T) -> u32 {
        Num::cttz(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn cttz_nonzero<T: Copy>(x: T) -> u32 {
        Num::cttz(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn bswap<T: Copy>(x: T) -> T {
        Num::bswap(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn bitreverse<T: Copy>(x: T) -> T {
        Num::bitreverse(x)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn three_way_compare<T: Copy>(lhs: T, rhss: T) -> Order {
        Num::cmp(lhs, rhss)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn add_with_overflow<T: Copy>(x: T, y: T) -> (T, bool) {
        Num::oadd(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn sub_with_overflow<T: Copy>(x: T, y: T) -> (T, bool) {
        Num::osub(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn mul_with_overflow<T: Copy>(x: T, y: T) -> (T, bool) {
        Num::omul(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn exact_div<T: Copy>(x: T, y: T) -> T {
        Num::div(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_div<T: Copy>(x: T, y: T) -> T {
        Num::div(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_rem<T: Copy>(x: T, y: T) -> T {
        Num::rem(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_shl<T: Copy, U: Copy>(x: T, y: U) -> T {
        Num::shl(x, Num::int(y))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_shr<T: Copy, U: Copy>(x: T, y: U) -> T {
        Num::shr(x, Num::int(y))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_add<T: Copy>(x: T, y: T) -> T {
        Num::wadd(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_sub<T: Copy>(x: T, y: T) -> T {
        Num::wsub(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn unchecked_mul<T: Copy>(x: T, y: T) -> T {
        Num::wmul(x, y)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn wrapping_add<T: Copy>(a: T, b: T) -> T {
        Num::wadd(a, b)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn wrapping_sub<T: Copy>(a: T, b: T) -> T {
        Num::wsub(a, b)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn wrapping_mul<T: Copy>(a: T, b: T) -> T {
        Num::wmul(a, b)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn saturating_add<T: Copy>(a: T, b: T) -> T {
        Num::sadd(a, b)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn saturating_sub<T: Copy>(a: T, b: T) -> T {
        Num::ssub(a, b)
    }

    // Numbers with a point. Core has bodies for those that are generic; which of them are instructions, says
    // `glob::INTRINSICS`.
    #[rustc_intrinsic]
    const fn sqrt<T>(x: T) -> T;
    #[rustc_intrinsic]
    const fn floor<T>(x: T) -> T;
    #[rustc_intrinsic]
    const fn ceil<T>(x: T) -> T;
    #[rustc_intrinsic]
    const fn trunc<T>(x: T) -> T;
    #[rustc_intrinsic]
    const fn round_ties_even<T>(x: T) -> T;
    #[rustc_intrinsic]
    const fn round<T>(x: T) -> T;
    macro_rules! floats {
        ($($n:ident $f:ident $t:ident)*) => { $( #[inline] pub const fn $n(x: $t) -> $t { $f(x) } )* }
    }
    floats! { sqrtf32 sqrt f32 sqrtf64 sqrt f64 floorf32 floor f32 floorf64 floor f64 ceilf32 ceil f32
    ceilf64 ceil f64 truncf32 trunc f32 truncf64 trunc f64 round_ties_even_f32 round_ties_even f32
    round_ties_even_f64 round_ties_even f64 roundf32 round f32 roundf64 round f64 }
    macro_rules! powi {
        ($n:ident $t:ident) => {
            pub fn $n(a: $t, x: i32) -> $t {
                let (mut a, mut b, mut r) = (a, x, 1.0);
                loop {
                    if b & 1 != 0 {
                        r *= a;
                    }
                    b /= 2;
                    if b == 0 {
                        break;
                    }
                    a *= a;
                }
                if x < 0 {
                    1.0 / r
                } else {
                    r
                }
            }
        };
    }
    powi! { powif32 f32 }
    powi! { powif64 f64 }
    pub const fn fmaf32(a: f32, b: f32, c: f32) -> f32 {
        // The product is exact as `f64`.
        odd_sum(a as f64 * b as f64, c as f64) as f32
    }
    /// The sum, with an odd last bit if it is not exact, so that rounding it again to fewer digits is right.
    pub const fn odd_sum(p: f64, z: f64) -> f64 {
        let s = p + z;
        let b = s.to_bits();
        if b >> 52 & 2047 == 2047 {
            return s;
        }
        let v = s - p;
        let e = (p - (s - v)) + (z - v);
        if e != 0.0 && b & 1 == 0 {
            f64::from_bits(if (e > 0.0) == (s > 0.0) { b + 1 } else { b - 1 })
        } else {
            s
        }
    }
    /// The digits of a number that is not 0, as 53 bits, and what the last one counts.
    const fn digits(x: f64) -> (u64, i32) {
        let b = x.to_bits();
        let (m, e) = (b & (1 << 52) - 1, (b >> 52 & 2047) as i32);
        if e != 0 {
            (m | 1 << 52, e - 1075)
        } else {
            let n = ctlz(m) - 11;
            (m << n, -1074 - n as i32)
        }
    }
    const fn sticky(x: u128, n: i32) -> u128 {
        if n == 0 {
            x
        } else if n > 127 {
            (x != 0) as u128
        } else {
            x >> n | (x << 128 - n != 0) as u128
        }
    }
    pub const fn fmaf64(a: f64, b: f64, c: f64) -> f64 {
        if !a.is_finite() || !b.is_finite() || a == 0.0 || b == 0.0 {
            return a * b + c;
        }
        if !c.is_finite() {
            return c + c;
        }
        if c == 0.0 {
            return a * b;
        }
        let ((ma, ea), (mb, eb), (mc, ec)) = (digits(a), digits(b), digits(c));
        // Both as numbers of the same last digit; what does not fit counts as more than nothing.
        let (mut p, mut e) = ((ma as u128 * mb as u128) << 20, ea + eb - 20);
        let z;
        let d = ec - e;
        if d > 73 {
            z = (mc as u128) << 73;
            p = sticky(p, d - 73);
            e = ec - 73;
        } else if d >= 0 {
            z = (mc as u128) << d;
        } else {
            z = sticky(mc as u128, -d);
        }
        let (np, nz) = ((a < 0.0) != (b < 0.0), c < 0.0);
        let (r, neg) = if np == nz {
            (p + z, np)
        } else if p > z {
            (p - z, np)
        } else if p < z {
            (z - p, nz)
        } else {
            return 0.0;
        };
        let mut n = 128 - Num::ctlz(r) as i32 - 53;
        if e + n < -1074 {
            n = -1074 - e;
        }
        let mut m = if n <= 0 {
            (r << -n) as u64
        } else {
            let q = sticky(r, n - 1);
            if n == 1 {
                (q >> 1) as u64 + (q & 1) as u64 * (q >> 1 & 1) as u64
            } else {
                let q = sticky(r, n - 2);
                (q >> 2) as u64 + (q & 3 == 3 || q & 7 == 6) as u64
            }
        };
        let x = e + n + 1074;
        m = if x >= 2046 { 2047 << 52 } else { m + ((x as u64) << 52) };
        f64::from_bits(if neg { m | 1 << 63 } else { m })
    }
    // `f16` and `f128`, see soft.rs: the routines are those of compiler_builtins.
    macro_rules! soft {
        ($($n:ident $s:ident ($($a:ident: $t:ident)*) $r:ident)*) => {
            mod soft_ { unsafe extern "C" { $( pub fn $s($($a: $t),*) -> $r; )* } }
            $( const fn $n($($a: $t),*) -> $r { unsafe { soft_::$s($($a),*) } } )*
        }
    }
    soft! { h2s __extendhfsf2(a: f16) f32 s2h __truncsfhf2(a: f32) f16 d2h __truncdfhf2(a: f64) f16
    h2q __extendhftf2(a: f16) f128 s2q __extendsftf2(a: f32) f128 d2q __extenddftf2(a: f64) f128
    q2h __trunctfhf2(a: f128) f16 q2s __trunctfsf2(a: f128) f32 q2d __trunctfdf2(a: f128) f64
        qmul __multf3(a: f128 b: f128) f128 qdiv __divtf3(a: f128 b: f128) f128
        qrem fmodf128(a: f128 b: f128) f128 qadd __addtf3(a: f128 b: f128) f128 qsub __subtf3(a: f128 b: f128) f128
        i2q __floattitf(a: i128) f128 u2q __floatuntitf(a: u128) f128 q2i128 __fixtfti(a: f128) i128
        q2u128 __fixunstfti(a: f128) u128
        qfma fmaf128(a: f128 b: f128 c: f128) f128 qsqrt sqrtf128(a: f128) f128
        qfloor floorf128(a: f128) f128 qceil ceilf128(a: f128) f128 qtrunc truncf128(a: f128) f128
        qeven rintf128(a: f128) f128 qround roundf128(a: f128) f128 }
    // The result is not of the same type everywhere.
    #[cfg(any(target_arch = "aarch64", target_arch = "wasm32"))]
    type Cmp = i32;
    #[cfg(not(any(target_arch = "aarch64", target_arch = "wasm32")))]
    type Cmp = isize;
    macro_rules! cmps {
        ($($n:ident $s:ident $o:tt)*) => {
            mod cmp_ { unsafe extern "C" { $( pub fn $s(a: f128, b: f128) -> super::Cmp; )* } }
            $( const fn $n(a: f128, b: f128) -> bool { unsafe { cmp_::$s(a, b) $o 0 } } )*
        }
    }
    cmps! { qeq __eqtf2 == qne __netf2 != qlt __lttf2 < qgt __gttf2 > qle __letf2 <= qge __getf2 >= }
    // Those out of range get as near as they can, NaN is 0.
    macro_rules! ints {
        ($($n:ident $t:ident)*) => {
            $(
                const fn $n(a: f128) -> $t {
                    let v = q2i128(a);
                    if v < $t::MIN as i128 { $t::MIN } else if v > $t::MAX as i128 { $t::MAX } else { v as $t }
                }
            )*
        }
    }
    ints! { q2i8 i8 q2i16 i16 q2i32 i32 q2i64 i64 q2isize isize q2u8 u8 q2u16 u16 q2u32 u32 q2u64 u64 q2usize usize }
    powi! { powif128 f128 }
    trait Fused: Copy {
        fn fma(a: Self, b: Self, c: Self) -> Self;
        fn powi(a: Self, x: i32) -> Self;
    }
    impl<T: Copy> Fused for T {
        default fn fma(a: T, b: T, c: T) -> T {
            wrong::<T, _>(fma::<T>)
        }
        default fn powi(a: T, x: i32) -> T {
            wrong::<T, _>(powi::<T>)
        }
    }
    impl Fused for f16 {
        fn fma(a: f16, b: f16, c: f16) -> f16 {
            fmaf64(a as f64, b as f64, c as f64) as f16
        }
        fn powi(a: f16, x: i32) -> f16 {
            powif32(a as f32, x) as f16
        }
    }
    impl Fused for f32 {
        #[inline]
        fn fma(a: f32, b: f32, c: f32) -> f32 {
            fmaf32(a, b, c)
        }
        fn powi(a: f32, x: i32) -> f32 {
            powif32(a, x)
        }
    }
    impl Fused for f64 {
        #[inline]
        fn fma(a: f64, b: f64, c: f64) -> f64 {
            fmaf64(a, b, c)
        }
        fn powi(a: f64, x: i32) -> f64 {
            powif64(a, x)
        }
    }
    impl Fused for f128 {
        fn fma(a: f128, b: f128, c: f128) -> f128 {
            qfma(a, b, c)
        }
        fn powi(a: f128, x: i32) -> f128 {
            powif128(a, x)
        }
    }
    #[rustc_intrinsic]
    #[inline]
    pub const fn fma<T: Copy>(a: T, b: T, c: T) -> T {
        Fused::fma(a, b, c)
    }
    #[rustc_intrinsic]
    pub fn powi<T: Copy>(a: T, x: i32) -> T {
        Fused::powi(a, x)
    }
    trait Real: Copy {
        fn add(a: Self, b: Self) -> Self;
        fn sub(a: Self, b: Self) -> Self;
        fn mul(a: Self, b: Self) -> Self;
        fn div(a: Self, b: Self) -> Self;
        fn rem(a: Self, b: Self) -> Self;
        fn to<I: Copy>(a: Self) -> I;
    }
    impl<T: Copy> Real for T {
        default fn add(a: T, b: T) -> T {
            wrong::<T, _>(fadd_fast::<T>)
        }
        default fn sub(a: T, b: T) -> T {
            wrong::<T, _>(fsub_fast::<T>)
        }
        default fn mul(a: T, b: T) -> T {
            wrong::<T, _>(fmul_fast::<T>)
        }
        default fn div(a: T, b: T) -> T {
            wrong::<T, _>(fdiv_fast::<T>)
        }
        default fn rem(a: T, b: T) -> T {
            wrong::<T, _>(frem_fast::<T>)
        }
        default fn to<I: Copy>(a: T) -> I {
            wrong::<T, _>(float_to_int_unchecked::<T, I>)
        }
    }
    /// To an integer of type `Self`.
    trait Whole: Copy {
        fn f32(x: f32) -> Self;
        fn f64(x: f64) -> Self;
        fn f16(x: f16) -> Self;
        fn f128(x: f128) -> Self;
    }
    impl<T: Copy> Whole for T {
        default fn f32(x: f32) -> T {
            wrong::<T, _>(float_to_int_unchecked::<f32, T>)
        }
        default fn f64(x: f64) -> T {
            wrong::<T, _>(float_to_int_unchecked::<f64, T>)
        }
        default fn f16(x: f16) -> T {
            wrong::<T, _>(float_to_int_unchecked::<f16, T>)
        }
        default fn f128(x: f128) -> T {
            wrong::<T, _>(float_to_int_unchecked::<f128, T>)
        }
    }
    macro_rules! whole {
        ($($t:ident)*) => {
            $(
                impl Whole for $t {
                    #[inline] fn f32(x: f32) -> $t { x as $t }
                    #[inline] fn f64(x: f64) -> $t { x as $t }
                    fn f16(x: f16) -> $t { x as $t }
                    fn f128(x: f128) -> $t { x as $t }
                }
            )*
        }
    }
    whole! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    macro_rules! real {
        ($($t:ident)*) => {
            $(
                impl Real for $t {
                    #[inline] fn add(a: $t, b: $t) -> $t { a + b }
                    #[inline] fn sub(a: $t, b: $t) -> $t { a - b }
                    #[inline] fn mul(a: $t, b: $t) -> $t { a * b }
                    #[inline] fn div(a: $t, b: $t) -> $t { a / b }
                    #[inline] fn rem(a: $t, b: $t) -> $t { a % b }
                    #[inline] fn to<I: Copy>(a: $t) -> I { <I as Whole>::$t(a) }
                }
            )*
        }
    }
    real! { f32 f64 f16 f128 }
    macro_rules! arith {
        ($($n:ident $m:ident $f:ident)*) => {
            $(
                #[rustc_intrinsic] #[inline] pub unsafe fn $n<T: Copy>(a: T, b: T) -> T { Real::$f(a, b) }
                #[rustc_intrinsic] #[inline] pub const fn $m<T: Copy>(a: T, b: T) -> T { Real::$f(a, b) }
            )*
        }
    }
    arith! { fadd_fast fadd_algebraic add fsub_fast fsub_algebraic sub fmul_fast fmul_algebraic mul
    fdiv_fast fdiv_algebraic div frem_fast frem_algebraic rem }
    #[rustc_intrinsic]
    #[inline]
    pub unsafe fn float_to_int_unchecked<Float: Copy, Int: Copy>(value: Float) -> Int {
        Real::to(value)
    }

    macro_rules! libm { ($($n:ident $s:ident $d:ident $q:ident)*) => {
    unsafe extern "C" { $( fn $s(x: f32) -> f32; fn $d(x: f64) -> f64; fn $q(x: f128) -> f128; )* }
    trait Libm: Copy { $( fn $n(self) -> Self; )* }
    impl<T: Copy> Libm for T { $( default fn $n(self) -> T { wrong::<T, _>(super::$n::<T>) } )* }
    impl Libm for f32 { $( fn $n(self) -> f32 { unsafe { $s(self) } } )* }
    impl Libm for f64 { $( fn $n(self) -> f64 { unsafe { $d(self) } } )* }
    impl Libm for f16 { $( fn $n(self) -> f16 { unsafe { $s(self as f32) as f16 } } )* }
    impl Libm for f128 { $( fn $n(self) -> f128 { unsafe { $q(self) } } )* }
} }
    mod libm_ {
        use super::wrong;
        libm! { sin sinf sin sinf128 cos cosf cos cosf128 exp expf exp expf128
        exp2 exp2f exp2 exp2f128 log logf log logf128 log10 log10f log10 log10f128 log2 log2f log2 log2f128 }
        macro_rules! calls { ($($n:ident $m:ident)*) => { $( pub fn $m<T: Copy>(x: T) -> T { Libm::$n(x) } )* } }
        calls! { sin sin_ cos cos_ exp exp_ exp2 exp2_ log log_ log10 log10_ log2 log2_ }
    }
    macro_rules! calls {
        ($($n:ident $m:ident)*) => { $( #[rustc_intrinsic] pub fn $n<T: Copy>(x: T) -> T { libm_::$m(x) } )* }
    }
    calls! { sin sin_ cos cos_ exp exp_ exp2 exp2_ log log_ log10 log10_ log2 log2_ }

    // Integers in memory that others change too. What a machine has no instruction for is tried until nobody
    // interferes; without threads nobody does.
    trait Atom: Copy {
        unsafe fn load(p: *const Self) -> Self;
        unsafe fn store(p: *mut Self, v: Self);
        unsafe fn xchg(p: *mut Self, v: Self) -> Self;
        unsafe fn cxchg(p: *mut Self, old: Self, v: Self) -> (Self, bool);
        unsafe fn xadd(p: *mut Self, v: Self) -> Self;
        unsafe fn xsub(p: *mut Self, v: Self) -> Self;
        unsafe fn and(p: *mut Self, v: Self) -> Self;
        unsafe fn nand(p: *mut Self, v: Self) -> Self;
        unsafe fn or(p: *mut Self, v: Self) -> Self;
        unsafe fn xor(p: *mut Self, v: Self) -> Self;
        /// With a sign, whatever the type says, and without.
        unsafe fn max(p: *mut Self, v: Self) -> Self;
        unsafe fn min(p: *mut Self, v: Self) -> Self;
        unsafe fn umax(p: *mut Self, v: Self) -> Self;
        unsafe fn umin(p: *mut Self, v: Self) -> Self;
    }
    macro_rules! no_atom { ($($n:ident($($a:ident: $t:ty),*) $r:ty, $of:expr;)*) => { impl<T: Copy> Atom for T {
        $( default unsafe fn $n($($a: $t),*) -> $r { wrong::<T, _>($of) } )*
    } } }
    no_atom! {
        load(p: *const T) T, atomic_load::<T, { SeqCst }, false>;
        store(p: *mut T, v: T) (), atomic_store::<T, { SeqCst }, false>;
        xchg(p: *mut T, v: T) T, atomic_xchg::<T, { SeqCst }>;
        cxchg(p: *mut T, old: T, v: T) (T, bool), atomic_cxchg::<T, { SeqCst }, { SeqCst }>;
        xadd(p: *mut T, v: T) T, atomic_xadd::<T, T, { SeqCst }>;
        xsub(p: *mut T, v: T) T, atomic_xsub::<T, T, { SeqCst }>;
        and(p: *mut T, v: T) T, atomic_and::<T, T, { SeqCst }>;
        nand(p: *mut T, v: T) T, atomic_nand::<T, T, { SeqCst }>;
        or(p: *mut T, v: T) T, atomic_or::<T, T, { SeqCst }>;
        xor(p: *mut T, v: T) T, atomic_xor::<T, T, { SeqCst }>;
        max(p: *mut T, v: T) T, atomic_max::<T, { SeqCst }>;
        min(p: *mut T, v: T) T, atomic_min::<T, { SeqCst }>;
        umax(p: *mut T, v: T) T, atomic_umax::<T, { SeqCst }>;
        umin(p: *mut T, v: T) T, atomic_umin::<T, { SeqCst }>;
    }
    /// A pointer is a number here.
    macro_rules! pointers { ($($c:ident: $($n:ident)*;)*) => { $( impl<P> Atom for *$c P {
        unsafe fn load(p: *const Self) -> Self { conv(<usize as Atom>::load(p as *const usize)) }
        unsafe fn store(p: *mut Self, v: Self) { <usize as Atom>::store(p as *mut usize, conv(v)) }
        unsafe fn cxchg(p: *mut Self, old: Self, v: Self) -> (Self, bool) {
            let (x, ok) = <usize as Atom>::cxchg(p as *mut usize, conv(old), conv(v)); (conv(x), ok)
        }
        $( unsafe fn $n(p: *mut Self, v: Self) -> Self { conv(<usize as Atom>::$n(p as *mut usize, conv(v))) } )*
    } )* } }
    pointers! {
        const: xchg xadd xsub and nand or xor max min umax umin;
        mut: xchg xadd xsub and nand or xor max min umax umin;
    }
    /// The greater and the smaller of two, by the types that have a sign and none.
    macro_rules! by_sign {
        ($t:ident $s:ident $u:ident) => {
            #[inline]
            unsafe fn max(p: *mut $t, v: $t) -> $t {
                Greatest::max(p as *mut $s, v as $s) as $t
            }
            #[inline]
            unsafe fn min(p: *mut $t, v: $t) -> $t {
                Greatest::min(p as *mut $s, v as $s) as $t
            }
            #[inline]
            unsafe fn umax(p: *mut $t, v: $t) -> $t {
                Greatest::max(p as *mut $u, v as $u) as $t
            }
            #[inline]
            unsafe fn umin(p: *mut $t, v: $t) -> $t {
                Greatest::min(p as *mut $u, v as $u) as $t
            }
        };
    }
    /// The same by the sign of the type.
    trait Greatest: Atom {
        unsafe fn max(p: *mut Self, v: Self) -> Self;
        unsafe fn min(p: *mut Self, v: Self) -> Self;
    }
    macro_rules! retry {
        ($p:ident $old:ident $new:expr) => {{
            let mut $old = Atom::load($p as *const Self);
            loop {
                let (x, ok) = Atom::cxchg($p, $old, $new);
                if ok {
                    return x;
                }
                $old = x;
            }
        }};
    }
    macro_rules! atoms { ($($t:ident $s:ident $u:ident;)*) => { $( impl Atom for $t {
    #[cfg(target_arch = "wasm32")] #[inline] unsafe fn load(p: *const $t) -> $t { *p }
    #[cfg(target_arch = "wasm32")] #[inline] unsafe fn store(p: *mut $t, v: $t) { *p = v }
    #[cfg(target_arch = "wasm32")] #[inline] unsafe fn xchg(p: *mut $t, v: $t) -> $t { let old = *p; *p = v; old }
    #[cfg(target_arch = "wasm32")] #[inline] unsafe fn cxchg(p: *mut $t, old: $t, v: $t) -> ($t, bool) {
        let x = *p; if x == old { *p = v; } (x, x == old)
    }
    #[cfg(target_arch = "wasm32")] #[inline] unsafe fn xadd(p: *mut $t, v: $t) -> $t {
        let old = *p; *p = wrapping_add(old, v); old
    }
    #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn load(p: *const $t) -> $t {
        atomic_load::<$t, { SeqCst }, false>(p)
    }
    #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn store(p: *mut $t, v: $t) {
        atomic_store::<$t, { SeqCst }, false>(p, v)
    }
    #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn xchg(p: *mut $t, v: $t) -> $t {
        atomic_xchg::<$t, { SeqCst }>(p, v)
    }
    #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn cxchg(p: *mut $t, old: $t, v: $t) -> ($t, bool) {
        atomic_cxchg::<$t, { SeqCst }, { SeqCst }>(p, old, v)
    }
    #[cfg(not(target_arch = "wasm32"))] #[inline] unsafe fn xadd(p: *mut $t, v: $t) -> $t {
        atomic_xadd::<$t, $t, { SeqCst }>(p, v)
    }
    #[cfg(target_arch = "aarch64")] #[inline] unsafe fn and(p: *mut $t, v: $t) -> $t {
        atomic_and::<$t, $t, { SeqCst }>(p, v)
    }
    #[cfg(target_arch = "aarch64")] #[inline] unsafe fn or(p: *mut $t, v: $t) -> $t {
        atomic_or::<$t, $t, { SeqCst }>(p, v)
    }
    #[cfg(target_arch = "aarch64")] #[inline] unsafe fn xor(p: *mut $t, v: $t) -> $t {
        atomic_xor::<$t, $t, { SeqCst }>(p, v)
    }
    #[cfg(not(target_arch = "aarch64"))] unsafe fn and(p: *mut $t, v: $t) -> $t { retry!(p old old & v) }
    #[cfg(not(target_arch = "aarch64"))] unsafe fn or(p: *mut $t, v: $t) -> $t { retry!(p old old | v) }
    #[cfg(not(target_arch = "aarch64"))] unsafe fn xor(p: *mut $t, v: $t) -> $t { retry!(p old old ^ v) }
    #[inline] unsafe fn xsub(p: *mut $t, v: $t) -> $t { Self::xadd(p, wrapping_sub(0 as $t, v)) }
    unsafe fn nand(p: *mut $t, v: $t) -> $t { retry!(p old !(old & v)) }
    by_sign! { $t $s $u }
}
    impl Greatest for $t {
    #[cfg(target_arch = "aarch64")] #[inline] unsafe fn max(p: *mut $t, v: $t) -> $t {
        atomic_max::<$t, { SeqCst }>(p, v)
    }
    #[cfg(target_arch = "aarch64")] #[inline] unsafe fn min(p: *mut $t, v: $t) -> $t {
        atomic_min::<$t, { SeqCst }>(p, v)
    }
    #[cfg(not(target_arch = "aarch64"))] unsafe fn max(p: *mut $t, v: $t) -> $t {
        retry!(p old if old > v { old } else { v })
    }
    #[cfg(not(target_arch = "aarch64"))] unsafe fn min(p: *mut $t, v: $t) -> $t {
        retry!(p old if old < v { old } else { v })
    }
} )* } }
    atoms! {
        i8 i8 u8; i16 i16 u16; i32 i32 u32; i64 i64 u64; isize isize usize;
        u8 i8 u8; u16 i16 u16; u32 i32 u32; u64 i64 u64; usize isize usize;
    }
    /// Those of 16 bytes: loads, stores and one exchange, of which all else is made. They have the strongest order.
    #[cfg(target_arch = "x86_64")]
    mod wide {
        use super::*;
        use crate::arch::x86_64::__m128i;
        fn has_avx<F>(_intrinsic: F) -> bool {
            avx_or_cmpxchg16b::<F>()
        }
        #[inline]
        pub unsafe fn load(p: *const u128) -> u128 {
            if has_avx(atomic_load::<u128, { SeqCst }, false>) {
                // Then all moves of 16 aligned bytes are atomic, and this may be memory that cannot be written.
                let v: __m128i;
                asm!("movdqa {v}, [{p}]", p = in(reg) p, v = out(xmm_reg) v, options(nostack, preserves_flags));
                conv(v)
            } else {
                cxchg(p as *mut u128, 0, 0)
            }
        }
        #[inline]
        pub unsafe fn store(p: *mut u128, v: u128) {
            if has_avx(atomic_store::<u128, { SeqCst }, false>) {
                let v: __m128i = conv(v);
                asm!("movdqa [{p}], {v}", "mfence", p = in(reg) p, v = in(xmm_reg) v,
                    options(nostack, preserves_flags));
            } else {
                let mut old = 0;
                loop {
                    let x = cxchg(p, old, v);
                    if x == old {
                        return;
                    }
                    old = x;
                }
            }
        }
        /// What was there; if that is `old`, it is `v` now. `core::arch` calls it where a program has asked whether the
        /// processor has the instruction.
        #[inline]
        pub unsafe fn cxchg(p: *mut u128, old: u128, v: u128) -> u128 {
            let (mut lo, mut hi) = (old as u64, (old >> 64) as u64);
            // `rbx` cannot be an operand.
            asm!(
                "xchg rsi, rbx",
                "lock cmpxchg16b [rdi]",
                "mov rbx, rsi",
                in("rdi") p,
                inout("rsi") v as u64 => _,
                in("rcx") (v >> 64) as u64,
                inout("rax") lo,
                inout("rdx") hi,
                options(nostack),
            );
            (hi as u128) << 64 | lo as u128
        }
    }
    /// The same. All processors of Apple have LSE and LSE2, with which pairs of registers are read and written at once.
    #[cfg(target_arch = "aarch64")]
    mod wide {
        use super::*;
        #[inline]
        pub unsafe fn load(p: *const u128) -> u128 {
            let lo: u64;
            let hi: u64;
            asm!(
                "ldar {lo}, [{p}]",
                "ldp {lo}, {hi}, [{p}]",
                "dmb ishld",
                p = in(reg) p,
                lo = out(reg) lo,
                hi = out(reg) hi,
                options(nostack, preserves_flags),
            );
            (hi as u128) << 64 | lo as u128
        }
        #[inline]
        pub unsafe fn store(p: *mut u128, v: u128) {
            asm!(
                "dmb ish",
                "stp {lo}, {hi}, [{p}]",
                "dmb ish",
                p = in(reg) p,
                lo = in(reg) v as u64,
                hi = in(reg) (v >> 64) as u64,
                options(nostack, preserves_flags),
            );
        }
        #[inline]
        pub unsafe fn cxchg(p: *mut u128, old: u128, v: u128) -> u128 {
            let (mut lo, mut hi) = (old as u64, (old >> 64) as u64);
            asm!(
                "caspal x2, x3, x4, x5, [{p}]",
                p = in(reg) p,
                inout("x2") lo,
                inout("x3") hi,
                in("x4") v as u64,
                in("x5") (v >> 64) as u64,
                options(nostack, preserves_flags),
            );
            (hi as u128) << 64 | lo as u128
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    macro_rules! wide_atoms { ($($t:ident)*) => { $( impl Atom for $t {
    unsafe fn load(p: *const $t) -> $t { if in_const() { *p } else { wide::load(p as *const u128) as $t } }
    unsafe fn store(p: *mut $t, v: $t) { if in_const() { *p = v } else { wide::store(p as *mut u128, v as u128) } }
    unsafe fn cxchg(p: *mut $t, old: $t, v: $t) -> ($t, bool) {
        if in_const() {
            let x = *p; if x == old { *p = v; } return (x, x == old);
        }
        let x = wide::cxchg(p as *mut u128, old as u128, v as u128) as $t; (x, x == old)
    }
    unsafe fn xchg(p: *mut $t, v: $t) -> $t { retry!(p old v) }
    unsafe fn xadd(p: *mut $t, v: $t) -> $t { retry!(p old wrapping_add(old, v)) }
    unsafe fn xsub(p: *mut $t, v: $t) -> $t { retry!(p old wrapping_sub(old, v)) }
    unsafe fn and(p: *mut $t, v: $t) -> $t { retry!(p old old & v) }
    unsafe fn nand(p: *mut $t, v: $t) -> $t { retry!(p old !(old & v)) }
    unsafe fn or(p: *mut $t, v: $t) -> $t { retry!(p old old | v) }
    unsafe fn xor(p: *mut $t, v: $t) -> $t { retry!(p old old ^ v) }
    by_sign! { $t i128 u128 }
}
    impl Greatest for $t {
    unsafe fn max(p: *mut $t, v: $t) -> $t { retry!(p old if old > v { old } else { v }) }
    unsafe fn min(p: *mut $t, v: $t) -> $t { retry!(p old if old < v { old } else { v }) }
} )* } }
    #[cfg(not(target_arch = "wasm32"))]
    wide_atoms! { i128 u128 }
    #[cfg(target_arch = "wasm32")]
    atoms! { i128 i128 u128; u128 i128 u128; }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_load<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(src: *const T) -> T {
        if in_const() {
            return *src;
        }
        Atom::load(src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_store<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(dst: *mut T, val: T) {
        if in_const() {
            *dst = val;
            return;
        }
        Atom::store(dst, val)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_xchg<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T {
        Atom::xchg(dst, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_cxchg<T: Copy, const ORD_SUCC: AtomicOrdering, const ORD_FAIL: AtomicOrdering>(
        dst: *mut T,
        old: T,
        src: T,
    ) -> (T, bool) {
        Atom::cxchg(dst, old, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_cxchgweak<T: Copy, const ORD_SUCC: AtomicOrdering, const ORD_FAIL: AtomicOrdering>(
        dst: *mut T,
        old: T,
        src: T,
    ) -> (T, bool) {
        Atom::cxchg(dst, old, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_xadd<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::xadd(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_xsub<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::xsub(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_and<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::and(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_nand<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::nand(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_or<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::or(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_xor<T: Copy, U: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: U) -> T {
        Atom::xor(dst, cut(&src))
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_max<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T {
        Atom::max(dst, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_min<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T {
        Atom::min(dst, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_umax<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T {
        Atom::umax(dst, src)
    }
    #[rustc_intrinsic]
    #[inline]
    pub const unsafe fn atomic_umin<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T {
        Atom::umin(dst, src)
    }
    #[rustc_intrinsic]
    pub const unsafe fn atomic_fence<const ORD: AtomicOrdering>() {
        atomic_fence::<ORD>()
    }
    #[rustc_intrinsic]
    pub const unsafe fn atomic_singlethreadfence<const ORD: AtomicOrdering>() {
        atomic_singlethreadfence::<ORD>()
    }
}
