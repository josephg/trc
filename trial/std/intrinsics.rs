#![feature(core_intrinsics, discriminant_kind)]
#![allow(internal_features)]
// Fns that are instructions: of all kinds of types, in fns with parameters, with what is dropped or moved.
use std::fmt::Debug;
use std::intrinsics as i;
use std::mem::{align_of, align_of_val, discriminant, needs_drop, replace, size_of, size_of_val, swap, take, transmute, ManuallyDrop, MaybeUninit};
#[inline(never)] fn hide<T>(x: T) -> T { std::hint::black_box(x) }
#[repr(align(32))] #[derive(Clone, Copy, Debug)] struct Wide([u8; 32]);
#[derive(Debug, Clone, PartialEq)] enum E { A, B(String), C { x: u64 }, D(Box<E>) }
#[repr(i8)] #[derive(Clone, Copy)] enum N { M = -5, P = 100 } #[repr(u128)] enum Q { X = 1 << 100, Y = 3 } enum Data { A(u8), B, C(u32) }
fn sizes<T>() -> (usize, usize, bool) { (const { i::size_of::<T>() }, const { i::align_of::<T>() }, const { i::needs_drop::<T>() }) }
fn vals<T: ?Sized>(x: &T) -> (usize, usize) { unsafe { (i::size_of_val(x), i::align_of_val(x)) } }
fn floats(x: f32, y: f64, a: u32, b: i64) -> (u32, i64, f32, f64, [u8; 8], i32) { unsafe { (transmute(x), transmute(y), transmute(a), transmute(b), transmute(y), transmute::<u32, i32>(a)) } }
fn shapes(s: &str, a: [u16; 8], b: u128, p: &u32, w: [u64; 4]) -> (usize, u128, [u32; 4], usize, Wide, [u8; 16]) { unsafe { let t: (usize, usize) = transmute(s); let q: *const u32 = transmute(p); (t.1, transmute(a), transmute(b), q as usize - transmute::<&u32, usize>(p), transmute(w), transmute(a)) } }
fn long<'a, T>(x: &'a T) -> &'static T { unsafe { transmute(x) } }
fn moved(x: String) -> usize { unsafe { let y: ManuallyDrop<String> = transmute(x); let z: String = transmute(y); z.len() } }
fn signs(a: i8, b: u8, c: char, d: bool, e: u16) -> (u8, i8, u32, u8, i16, Option<std::num::NonZeroU8>) { unsafe { (transmute(a), transmute(b), transmute(c), transmute(d), transmute(e), transmute(b)) } }
fn unit() -> ((), [u8; 0]) { unsafe { (transmute::<[u8; 0], ()>([]), transmute(())) } }
fn call(f: fn(i32) -> i32) -> i32 { unsafe { let p: *const () = transmute(f); let g: fn(i32) -> i32 = transmute(p); g(4) + transmute::<usize, fn(i32) -> i32>(p as usize)(1) } }
fn read<T: Clone + Debug>(l: &[T], n: usize) -> T { unsafe { let p = i::offset(l.as_ptr(), n); let q = i::offset(p, -1isize); let r = i::offset(q, 1isize); T::clone(&ManuallyDrop::new(i::read_via_copy(r))) } }

fn wraps(a: u8, b: u8, c: i64, d: i64, e: u128, f: i128) -> (u8, u8, u8, i64, i64, u128, i128) { (i::wrapping_add(a, b), i::wrapping_sub(a, b), i::wrapping_mul(a, b), i::wrapping_add(c, d), i::wrapping_mul(c, d), i::wrapping_mul(e, e), i::wrapping_sub(f, f + 1)) }
fn unchecked(a: u32, b: i16) -> (u32, i16) { unsafe { (i::unchecked_add(a, 1), i::unchecked_mul(b, 3)) } }
fn over(a: i32, b: i32, c: u64) -> ((i32, bool), (i32, bool), (u64, bool), u32, u32, u64, u32) { (i::add_with_overflow(a, b), i::sub_with_overflow(a, b), i::mul_with_overflow(c, c), i::ctpop(c), i::ctlz(a), i::bswap(c), i::rotate_left(a as u32, 7)) }
fn math(x: f64, y: f32) -> (f64, f64, f32, f32) { (i::sqrt(x), i::floor(x), i::ceil(y), i::trunc(y)) }
fn numbers(l: &[E], n: N, q: &Q) -> (Vec<isize>, i8, u128, bool) { (l.iter().map(|e| i::discriminant_value(e)).collect(), i::discriminant_value(&n), i::discriminant_value(q), discriminant(&l[0]) == discriminant(&l[1])) }
fn number<T>(x: &T) -> <T as std::marker::DiscriminantKind>::Discriminant { i::discriminant_value(x) }
fn number2(x: &Data) -> isize { let n = i::discriminant_value(x); match x { Data::A(k) => n + *k as isize, Data::B => n * 10, Data::C(k) => n * 100 + *k as isize } }
fn never(n: u8) -> u8 { match n { 0 => 1, 1 => 2, _ => unsafe { i::unreachable() } } }
fn swaps() -> (String, String, Vec<u8>) { let (mut a, mut b) = ("a".to_string(), "b".to_string()); swap(&mut a, &mut b); let c = replace(&mut a, "c".into()); let mut v = vec![1u8]; let w = take(&mut v); (a + &c, b, w) }
fn unset<T: Copy>(x: T) -> [T; 3] { unsafe { let mut l: [MaybeUninit<T>; 3] = MaybeUninit::uninit().assume_init(); for m in &mut l { m.write(x); } i::read_via_copy(&raw const l as *const [T; 3]) } }
fn all<T: Clone + Debug + 'static>(l: &[T]) { println!("{:?} {:?} {:?} {:?} {:?}", sizes::<T>(), sizes::<Option<T>>(), vals(l), vals(&l[0]), read(l, 1)); println!("{:?} {}", long(&l[0]), const { i::type_name::<T>() }.len() > 0); }
fn main() {
    all(&[1u8, 2, 3]); all(&["x".to_string(), "y".to_string()]); all(&[(1u64, 'c'), (2, 'd')]); all(&[(), ()]); all(&[E::A, E::D(Box::new(E::B("s".into())))]); all(&[Wide([1; 32]), Wide([3; 32])]); all(&["fat", "pointer"]); all(&[u128::MAX, 7]);
    println!("{:?} {:?} {:?}", vals("text"), vals(&[1u32, 2][..]), (size_of::<E>(), align_of::<Wide>(), needs_drop::<E>(), size_of_val("abc"), align_of_val(&5u16)));
    println!("{:?} {:?}", floats(hide(1.5), hide(-0.1), hide(0xc0490fdb), hide(-1)), floats(1.0, 2.0, 3, 4)); let k = 5; println!("{:?}", shapes("hello", [1, 2, 3, 4, 5, 6, 7, 8], 1 << 64 | 9, &k, [1, 2, 3, 4]));
    println!("{} {:?} {:?} {}", moved("moved".into()), signs(hide(-1), hide(200), 'z', true, hide(65535)), unit(), call(|x| x * 3)); println!("{:?}", signs(-128, 0, 'a', false, 1));
    println!("{:?}", wraps(hide(200), hide(100), hide(i64::MAX), hide(2), hide(u128::MAX - 3), hide(5))); println!("{:?} {:?} {:?}", unchecked(hide(6), hide(-7)), over(hide(i32::MAX), hide(1), hide(1 << 40)), math(hide(2.25), hide(-1.5)));
    let l = [E::A, E::B("b".into()), E::C { x: 1 }, E::D(Box::new(E::A))]; println!("{:?} {:?}", numbers(&l, N::P, &Q::X), numbers(&l, N::M, &Q::Y)); println!("{:?} {:?} {:?} {:?}", number(&l[2]), number(&N::M), number(&Q::X), number(&5u8));
    println!("{} {} {} {}", number2(&Data::A(4)), number2(&Data::B), number2(&Data::C(9)), never(hide(1))); println!("{:?} {:?} {:?}", swaps(), unset((1u8, 2u32)), unset("s"));
}
