// The bodies of `core::intrinsics::simd`, by lanes: for all types, on all targets, in constants too. The compiler puts
// this module behind intrins.rs. A lane is an `i128` or an `f64` here, which hold every value that one can have. Slow;
// what programs use becomes an instruction instead, see simd.md.
mod simd_ {
    #![allow(warnings)]
    use super::intrinsics_::{
        ceilf64, cos, exp, exp2, floorf64, fmaf64, log, log10, log2, odd_sum, round_ties_even_f64, roundf64, sin,
        sqrtf64, stop, truncf64,
    };
    use crate::{
        intrinsics::{simd::SimdAlign, *},
        mem::MaybeUninit as MU,
        ptr::null,
    };

    /// What the lanes of a vector are, or a number: log2 of the size, 4 if it has a sign, 8 if it has a point; 256
    /// times how many there are; 2^32 times the size of what pointers point to.
    #[rustc_intrinsic]
    const fn lanes_of<T>() -> u64;
    const fn kind<T>() -> u32 {
        lanes_of::<T>() as u32 & 15
    }
    const fn count<T>() -> usize {
        (lanes_of::<T>() as u32 >> 8) as usize
    }
    const fn bits(k: u32) -> u32 {
        8 << (k & 3)
    }
    const fn low(k: u32) -> i128 {
        if k & 4 != 0 {
            -1 << bits(k) - 1
        } else {
            0
        }
    }
    const fn high(k: u32) -> i128 {
        if k & 4 != 0 {
            (1 << bits(k) - 1) - 1
        } else {
            (1 << bits(k)) - 1
        }
    }
    /// Lane `i` of those at `p`, as an integer, also if it has a point.
    const unsafe fn get(p: *const u8, k: u32, i: usize) -> i128 {
        match k & 7 {
            0 => *p.add(i) as i128,
            1 => *(p as *const u16).add(i) as i128,
            2 => *(p as *const u32).add(i) as i128,
            3 => *(p as *const u64).add(i) as i128,
            4 => *(p as *const i8).add(i) as i128,
            5 => *(p as *const i16).add(i) as i128,
            6 => *(p as *const i32).add(i) as i128,
            _ => *(p as *const i64).add(i) as i128,
        }
    }
    const unsafe fn set(p: *mut u8, k: u32, i: usize, v: i128) {
        match k & 3 {
            0 => *p.add(i) = v as u8,
            1 => *(p as *mut u16).add(i) = v as u16,
            2 => *(p as *mut u32).add(i) = v as u32,
            _ => *(p as *mut u64).add(i) = v as u64,
        }
    }
    const unsafe fn getf(p: *const u8, k: u32, i: usize) -> f64 {
        if k == 10 {
            *(p as *const f32).add(i) as f64
        } else if k == 11 {
            *(p as *const f64).add(i)
        } else if k == 9 {
            *(p as *const f16).add(i) as f64
        } else {
            stop()
        }
    }
    const unsafe fn setf(p: *mut u8, k: u32, i: usize, v: f64) {
        if k == 10 {
            *(p as *mut f32).add(i) = v as f32
        } else if k == 11 {
            *(p as *mut f64).add(i) = v
        } else if k == 9 {
            *(p as *mut f16).add(i) = v as f16
        } else {
            stop()
        }
    }
    /// As the lanes hold it.
    const fn fit(k: u32, v: f64) -> f64 {
        if k == 10 {
            v as f32 as f64
        } else if k == 9 {
            v as f16 as f64
        } else {
            v
        }
    }
    /// `x * y + z`, rounded once, for lanes of this kind.
    const fn fused(k: u32, x: f64, y: f64, z: f64) -> f64 {
        if k == 11 {
            fmaf64(x, y, z)
        } else {
            odd_sum(x * y, z)
        }
    }
    /// In the lanes of this integer that may be too large.
    const fn clamp(k: u32, v: i128) -> i128 {
        if v < low(k) {
            low(k)
        } else if v > high(k) {
            high(k)
        } else {
            v
        }
    }
    const fn uns(k: u32, v: i128) -> u128 {
        v as u128 & high(k & 3) as u128
    }
    /// Has the mask that lane?
    const unsafe fn on(p: *const u8, k: u32, i: usize) -> bool {
        get(p, k, i) & 1 != 0
    }

    macro_rules! at {
        ($x:ident) => {
            &raw const $x as *const u8
        };
    }
    /// An `R` of which `$b` writes lane `$i` to `$r`, lanes that are there only for the size are 0.
    macro_rules! make {
        ($R:ident $r:ident $i:ident $b:block) => {{
            let mut o = MU::<$R>::zeroed();
            let $r = o.as_mut_ptr() as *mut u8;
            let mut $i = 0;
            while $i < count::<$R>() {
                $b;
                $i += 1;
            }
            o.assume_init()
        }};
    }
    /// Of the lanes of `T`: as integers, as numbers with a point.
    macro_rules! lanewise { ($($n:ident ($($a:ident)*) $k:ident $i:expr,
        $f:expr;)*) => { $( #[rustc_intrinsic] pub const unsafe fn $n<T>($($a: T),*) -> T {
    $( let $a = MU::new($a); )*
    let $k = kind::<T>();
    make!(T r i {
        if $k & 8 == 0 { $( let $a = get(at!($a), $k, i); )* set(r, $k, i,
            $i); } else { $( let $a = getf(at!($a), $k, i); )* setf(r, $k, i, $f); } })
} )* } }
    lanewise! {
        simd_add(x y) k x + y, x + y;
        simd_sub(lhs rhs) k lhs - rhs, lhs - rhs;
        simd_mul(x y) k x.wrapping_mul(y), x * y;
        simd_div(lhs rhs) k lhs / rhs, lhs / rhs;
        simd_rem(lhs rhs) k lhs % rhs, lhs % rhs;
        simd_shl(lhs rhs) k lhs << (rhs & 63), stop();
        simd_shr(lhs rhs) k lhs >> (rhs & 63), stop();
        simd_and(x y) k x & y, stop();
        simd_or(x y) k x | y, stop();
        simd_xor(x y) k x ^ y, stop();
        simd_funnel_shl(a b shift) k {
            let n = uns(k, shift) as u32 % bits(k); if n == 0 { a } else { a << n | (uns(k, b) >> bits(k) - n) as i128 }
        }, stop();
        simd_funnel_shr(a b shift) k {
            let n = uns(k, shift) as u32 % bits(k); if n == 0 { b } else { a << bits(k) - n | (uns(k, b) >> n) as i128 }
        }, stop();
        simd_carryless_mul(a b) k {
            let (mut r, mut j) = (0u128, 0);
            while j < bits(k) { if b >> j & 1 != 0 { r ^= uns(k, a) << j; } j += 1; } r as i128
        }, stop();
        simd_neg(x) k -x, -x;
        simd_fabs(x) k stop(), x.abs();
        simd_minimum_number_nsz(x y) k stop(), x.min(y);
        simd_maximum_number_nsz(x y) k stop(), x.max(y);
        simd_saturating_add(x y) k clamp(k, x + y), stop(); simd_saturating_sub(lhs rhs) k clamp(k, lhs - rhs), stop();
        simd_bswap(x) k ((uns(k, x) as u64).swap_bytes() >> 64 - bits(k)) as i128, stop();
        simd_bitreverse(x) k ((uns(k, x) as u64).reverse_bits() >> 64 - bits(k)) as i128, stop();
        simd_ctlz(x) k ((uns(k, x) as u64).leading_zeros() + bits(k) - 64) as i128, stop();
        simd_ctpop(x) k (uns(k, x) as u64).count_ones() as i128, stop();
        simd_cttz(x) k {
            let n = (x as u64).trailing_zeros(); if n > bits(k) { bits(k) as i128 } else { n as i128 }
        }, stop();
        simd_ceil(x) k stop(), ceilf64(x);
        simd_floor(x) k stop(), floorf64(x);
        simd_round(x) k stop(), roundf64(x);
        simd_round_ties_even(x) k stop(), round_ties_even_f64(x);
        simd_trunc(x) k stop(), truncf64(x);
        simd_fsqrt(x) k stop(), sqrtf64(x);
        simd_fma(x y z) k stop(), fused(k, x, y, z);
        simd_relaxed_fma(x y z) k stop(), fused(k, x, y, z);
    }
    macro_rules! libm {
        ($($n:ident $f:ident)*) => {
            $(
                #[rustc_intrinsic] pub unsafe fn $n<T>(a: T) -> T {
                    let a = MU::new(a);
                    let k = kind::<T>();
                    make!(T r i { let v = getf(at!(a), k, i); setf(r, k, i,
                        if k == 10 { $f(v as f32) as f64 } else { $f(v) }); })
                }
            )*
        }
    }
    libm! { simd_fsin sin simd_fcos cos simd_fexp exp simd_fexp2 exp2 simd_flog10 log10 simd_flog2 log2 simd_flog log }
    macro_rules! compare { ($($n:ident $o:tt)*) => { $( #[rustc_intrinsic] pub const unsafe fn $n<T,
        U>(x: T, y: T) -> U {
    let (x, y, k) = (MU::new(x), MU::new(y), kind::<T>());
    make!(U r i { let v =
        if k & 8 == 0 { get(at!(x), k, i) $o get(at!(y), k, i) } else { getf(at!(x), k, i) $o getf(at!(y), k,
            i) }; set(r, kind::<U>(), i, -(v as i128)); })
} )* } }
    compare! { simd_eq == simd_ne != simd_lt < simd_le <= simd_gt > simd_ge >= }

    // Between vectors and numbers.
    #[rustc_intrinsic]
    pub const unsafe fn simd_extract_dyn<T, U>(x: T, idx: u32) -> U {
        let x = MU::new(x);
        (at!(x) as *const U).add(idx as usize).read()
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_insert_dyn<T, U>(x: T, idx: u32, val: U) -> T {
        let mut x = MU::new(x);
        (x.as_mut_ptr() as *mut U).add(idx as usize).write(val);
        x.assume_init()
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_extract<T, U>(x: T, idx: u32) -> U {
        simd_extract_dyn(x, idx)
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_insert<T, U>(x: T, idx: u32, val: U) -> T {
        simd_insert_dyn(x, idx, val)
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_splat<T, U>(value: U) -> T {
        let v = MU::new(value);
        make!(T r i { (r as *mut MU<U>).add(i).write((&raw const v).read()); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_shuffle<T, U, V>(x: T, y: T, idx: U) -> V {
        let (x, y, idx, k, n) = (MU::new(x), MU::new(y), MU::new(idx), kind::<T>(), count::<T>());
        make!(V r i { let j = *(at!(idx) as *const u32).add(i) as usize; set(r, k, i,
            if j < n { get(at!(x), k, j) } else { get(at!(y), k, j - n) }); })
    }
    macro_rules! number {
        ($U:ident $k:ident $v:expr) => {{
            let mut o = MU::<$U>::uninit();
            set(o.as_mut_ptr() as *mut u8, $k, 0, $v);
            o.assume_init()
        }};
        ($U:ident $k:ident point $v:expr) => {{
            let mut o = MU::<$U>::uninit();
            setf(o.as_mut_ptr() as *mut u8, $k, 0, $v);
            o.assume_init()
        }};
    }
    /// `$s` with each lane, from the start or lane 0 on.
    macro_rules! reduce { ($($n:ident($($y:ident)?) $s:ident $a:ident $k:ident $i:expr,
        $f:expr;)*) => { $( #[rustc_intrinsic] pub const unsafe fn $n<T, U>(x: T $(, $y: U)?) -> U {
    let ($k, x, mut i) = (kind::<T>(), MU::new(x), 0);
    if $k & 8 == 0 {
        let mut $s = { i = 1; get(at!(x), $k, 0) };
        $(
            let $y = MU::new($y); i = 0; $s = get(at!($y), $k, 0);
        )? while i < count::<T>() { let $a = get(at!(x), $k, i); $s = $i; i += 1; } number!(U $k $s)
    }
    else {
        let mut $s = { i = 1; getf(at!(x), $k, 0) };
        $(
            let $y = MU::new($y); i = 0; $s = getf(at!($y), $k, 0);
        )? while i < count::<T>() { let $a = getf(at!(x), $k, i); $s = fit($k, $f); i += 1; } number!(U $k point $s)
    }
} )* } }
    reduce! {
        simd_reduce_add_ordered(y) s a k s.wrapping_add(a), s + a;
        simd_reduce_add_unordered() s a k s.wrapping_add(a), s + a;
        simd_reduce_mul_ordered(y) s a k s.wrapping_mul(a), s * a;
        simd_reduce_mul_unordered() s a k s.wrapping_mul(a), s * a;
        simd_reduce_max() s a k if a > s { a } else { s }, s.max(a);
        simd_reduce_min() s a k if a < s { a } else { s }, s.min(a);
        simd_reduce_and() s a k s & a, stop();
        simd_reduce_or() s a k s | a, stop();
        simd_reduce_xor() s a k s ^ a, stop();
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_reduce_all<T>(x: T) -> bool {
        let (x, k, mut i) = (MU::new(x), kind::<T>(), 0);
        while i < count::<T>() {
            if !on(at!(x), k, i) {
                return false;
            }
            i += 1;
        }
        true
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_reduce_any<T>(x: T) -> bool {
        let (x, k, mut i) = (MU::new(x), kind::<T>(), 0);
        while i < count::<T>() {
            if on(at!(x), k, i) {
                return true;
            }
            i += 1;
        }
        false
    }
    /// A bit for each lane: an integer or an array of bytes, the first lane is the lowest bit.
    #[rustc_intrinsic]
    pub const unsafe fn simd_bitmask<T, U>(x: T) -> U {
        let (x, k, mut o, mut i) = (MU::new(x), kind::<T>(), MU::<U>::zeroed(), 0);
        while i < count::<T>() {
            if on(at!(x), k, i) {
                *(o.as_mut_ptr() as *mut u8).add(i / 8) |= 1 << i % 8;
            }
            i += 1;
        }
        o.assume_init()
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_select_bitmask<M, T>(m: M, yes: T, no: T) -> T {
        let (m, x, y, k) = (MU::new(m), MU::new(yes), MU::new(no), kind::<T>());
        make!(T r i { set(r, k, i,
            if *(at!(m)).add(i / 8) >> i % 8 & 1 != 0 { get(at!(x), k, i) } else { get(at!(y), k, i) }); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_select<M, T>(mask: M, if_true: T, if_false: T) -> T {
        let (m, x, y, k) = (MU::new(mask), MU::new(if_true), MU::new(if_false), kind::<T>());
        make!(T r i { set(r, k, i, if on(at!(m), kind::<M>(), i) { get(at!(x), k, i) } else { get(at!(y), k, i) }); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_as<T, U>(x: T) -> U {
        let (x, k, u) = (MU::new(x), kind::<T>(), kind::<U>());
        make!(U r i {
            if k & 8 == 0 {
                let v = get(at!(x), k, i);
                if u & 8 == 0 {
                    set(r, u, i, v);
                } else if u == 10 {
                    *(r as *mut f32).add(i) = v as f32;
                } else {
                    setf(r, u, i, v as f64);
                }
            }
            else {
                let v = getf(at!(x), k, i);
                if u & 8 != 0 { setf(r, u, i, v); } else { set(r, u, i, clamp(u, v as i128)); }
            }
        })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_cast<T, U>(x: T) -> U {
        simd_as(x)
    }

    // Memory and pointers, which are lanes like integers of their size; in a constant only those that are none.
    const unsafe fn pointer(p: *const u8, i: usize) -> *mut u8 {
        *(p as *const *mut u8).add(i)
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_gather<T, U, V>(val: T, ptr: U, mask: V) -> T {
        let (x, p, m, k) = (MU::new(val), MU::new(ptr), MU::new(mask), kind::<T>());
        make!(T r i { set(r, k, i,
            if on(at!(m), kind::<V>(), i) { get(pointer(at!(p), i), k, 0) } else { get(at!(x), k, i) }); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_scatter<T, U, V>(val: T, ptr: U, mask: V) {
        let (x, p, m, k, mut i) = (MU::new(val), MU::new(ptr), MU::new(mask), kind::<T>(), 0);
        while i < count::<T>() {
            if on(at!(m), kind::<V>(), i) {
                set(pointer(at!(p), i), k, 0, get(at!(x), k, i));
            }
            i += 1;
        }
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_masked_load<V, U, T, const ALIGN: SimdAlign>(mask: V, ptr: U, val: T) -> T {
        let (x, p, m, k) = (MU::new(val), MU::new(ptr), MU::new(mask), kind::<T>());
        make!(T r i { set(r, k, i,
            if on(at!(m), kind::<V>(), i) { get(pointer(at!(p), 0), k, i) } else { get(at!(x), k, i) }); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_masked_store<V, U, T, const ALIGN: SimdAlign>(mask: V, ptr: U, val: T) {
        let (x, p, m, k, mut i) = (MU::new(val), MU::new(ptr), MU::new(mask), kind::<T>(), 0);
        while i < count::<T>() {
            if on(at!(m), kind::<V>(), i) {
                set(pointer(at!(p), 0), k, i, get(at!(x), k, i));
            }
            i += 1;
        }
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_arith_offset<T, U>(ptr: T, offset: U) -> T {
        let (p, n) = (MU::new(ptr), MU::new(offset));
        make!(T r i { *(r as *mut *mut u8).add(i) = pointer(at!(p),
            i).wrapping_byte_offset(get(at!(n), kind::<U>(), i) as isize * (lanes_of::<T>() >> 32) as isize); })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_cast_ptr<T, U>(ptr: T) -> U {
        let p = MU::new(ptr);
        make!(U r i { *(r as *mut *mut u8).add(i) = pointer(at!(p), i); })
    }
    #[rustc_intrinsic]
    pub unsafe fn simd_expose_provenance<T, U>(ptr: T) -> U {
        let p = MU::new(ptr);
        make!(U r i { *(r as *mut usize).add(i) = pointer(at!(p), i) as usize; })
    }
    #[rustc_intrinsic]
    pub const unsafe fn simd_with_exposed_provenance<T, U>(addr: T) -> U {
        let p = MU::new(addr);
        make!(U r i { *(r as *mut *mut u8).add(i) = pointer(at!(p), i); })
    }
}
