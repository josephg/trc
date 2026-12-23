// The types that the docs of fn pointers ("ABI compatibility") promise to be passed and returned alike, through fn pointers of the other type, in the Rust ABI and in that of C.
#![allow(improper_ctypes_definitions, dead_code)]
use std::{cell::{Cell, UnsafeCell}, cmp::Reverse, hint::black_box, marker::PhantomData, mem::{size_of, transmute, transmute_copy, ManuallyDrop, MaybeUninit}, num::*, pin::Pin, ptr::NonNull};
#[repr(transparent)] struct T<A>(A);
#[repr(transparent)] struct U<A>((), A, [u8; 0], PhantomData<A>);
#[repr(transparent)] enum V<A> { V(A) }
enum Opt<A> { No, Yes(A) }
enum Two<A> { Yes { a: A }, No((), [u8; 0]) }
fn bytes<A>(x: &A) -> u128 { let mut b = [0u8; 16]; unsafe { std::ptr::copy_nonoverlapping(x as *const A as *const u8, b.as_mut_ptr(), size_of::<A>()); } u128::from_le_bytes(b) }
macro_rules! abi { ($n:ident $($x:tt)*) => {
    fn $n<A: 'static, B: 'static>(name: &str, v: u128) {
        // What comes before and after must not move.
        $($x)* fn f<A>(i: u8, x: A, j: i64, y: A) -> A { assert!(i == 200 && j == -7, "moved"); assert!(bytes(&x) == bytes(&y)); std::mem::forget(y); x }
        assert!(size_of::<A>() == size_of::<B>());
        let g: $($x)* fn(u8, B, i64, B) -> B = unsafe { transmute(f::<A> as $($x)* fn(u8, A, i64, A) -> A) };
        let at = |v: &u128| unsafe { transmute_copy::<u128, B>(v) };
        let r = black_box(g)(200, at(&v), -7, at(&v));
        assert!(bytes(&r) == bytes(&ManuallyDrop::new(at(&v))), "{name}");
        std::mem::forget(r);
    }
} }
abi! { rust }
abi! { c extern "C" }
macro_rules! same { ($v:expr; $a:ty $(, $b:ty)*) => { $(
    rust::<$a, $b>(stringify!($b), $v as u128); rust::<$b, $a>(stringify!($b), $v as u128); c::<$a, $b>(stringify!($b), $v as u128); c::<$b, $a>(stringify!($b), $v as u128);
)* } }
macro_rules! wraps { ($($v:expr, $t:ty;)*) => { $(
    same!($v; $t, T<$t>, U<$t>, V<$t>, T<U<$t>>, ManuallyDrop<$t>, MaybeUninit<$t>, UnsafeCell<$t>, Cell<$t>, Reverse<$t>, T<ManuallyDrop<$t>>);
)* } }
macro_rules! nonzero { ($($v:expr, $t:ty;)*) => { $( same!($v as $t; $t, NonZero<$t>, Option<NonZero<$t>>, T<NonZero<$t>>, Option<T<NonZero<$t>>>, T<Option<NonZero<$t>>>, Opt<NonZero<$t>>, Two<NonZero<$t>>, Result<NonZero<$t>, ()>, Result<(), NonZero<$t>>); )* } }
trait Tr { fn t(&self) -> i32; } impl Tr for u32 { fn t(&self) -> i32 { *self as i32 } }
fn main() {
    let (p, q) = (&77u32 as *const u32, &[1u32, 2, 3][..] as *const [u32]);
    let (p, q) = (p as usize, unsafe { let mut b = [0u8; 16]; std::ptr::copy_nonoverlapping(&q as *const _ as *const u8, b.as_mut_ptr(), size_of::<*const [u32]>()); u128::from_le_bytes(b) });
    same!(p; *const u32, *mut u32, &u32, &mut u32, Box<u32>, NonNull<u32>, NonNull<[u64; 9]>, *const (), Box<[u16; 5]>);
    same!(p; *const u32, Option<&u32>, Option<&mut u32>, Option<Box<u32>>, Option<NonNull<u8>>, Option<T<&u32>>, T<Option<&u32>>, Opt<&u32>, Two<Box<u32>>, Result<&u32, ()>, Pin<&u32>, Option<Pin<&u32>>, Option<Pin<Box<u32>>>, ManuallyDrop<Box<u32>>, MaybeUninit<Box<u32>>, V<Option<V<Box<u32>>>>);
    same!(0; *const u32, Option<&u32>, Option<Box<u32>>, Option<NonNull<u8>>, Opt<&u32>, Two<&u32>, Result<(), &u32>);
    same!(p; fn(), fn(i32) -> i32, extern "C" fn(), unsafe fn(), Option<fn()>, Option<extern "C" fn(u8)>, T<fn()>, Option<T<fn()>>, Opt<fn()>);
    rust::<*const [u32], &[u32]>("fat", q); rust::<Box<[u32]>, *const [u32]>("fat", q); rust::<*mut [u32], NonNull<[u32]>>("fat", q); rust::<Option<&[u32]>, *const [u32]>("fat", q); rust::<&[u32], Option<Box<[u32]>>>("fat", q); rust::<&str, *const [u8]>("fat", q);
    rust::<Option<NonNull<[u32]>>, T<&[u32]>>("fat", q); rust::<T<Option<&str>>, Option<Box<str>>>("fat", q); rust::<Option<Box<dyn Tr>>, &dyn Tr>("fat", q); rust::<Pin<Box<dyn Tr>>, Option<&dyn Tr>>("fat", q);
    same!(5usize; usize, NonZeroUsize); same!(-5isize; isize, NonZeroIsize);
    if size_of::<usize>() == 4 { rust::<usize, u32>("usize", 1 << 31); }
    #[cfg(target_pointer_width = "64")] { rust::<usize, u64>("usize", 1 << 40); rust::<isize, i64>("isize", 1 << 40); }
    same!('x' as u32; char, u32);
    wraps! { -5i8 as u8, i8; 250u8, u8; -5i16 as u16, i16; 65000u16, u16; true, bool; -9i32 as u32, i32; 4000000000u32, u32; -1i64 as u64, i64; 1u64 << 63, u64; -3i128, i128; 1.5f32.to_bits(), f32; 2.5f64.to_bits(), f64; 'y' as u32, char; }
    nonzero! { 0, i8; -1, i8; 200, u8; -300, i16; 0, u16; 65535, u16; -1, i32; 0, u32; 1 << 31, u32; -1, i64; 0, u64; }
    println!("ok");
}
