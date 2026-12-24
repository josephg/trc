// What only constants can ask, and macros that stand for `builtin # ..`.
#![feature(core_intrinsics, type_ascription, variant_count)]
#![allow(dead_code, internal_features)]
use std::mem::variant_count;

enum Void {}
enum Three {
    A,
    B(u32),
    C { x: u8 },
}
struct Count<T>(T);
impl<T> Count<T> {
    const N: usize = variant_count::<T>();
}
const fn name<T>(_: &T) -> &'static str {
    const { std::intrinsics::type_name::<T>() }
}
const NAME: &str = name(&(1u8, 2.5f32));

struct Nothing;
#[repr(transparent)]
struct Thin {
    value: u16,
    a: std::pin::Pin<Nothing>,
    b: std::cell::UnsafeCell<Nothing>,
    c: std::mem::MaybeUninit<Nothing>,
}

fn main() {
    const N: usize = variant_count::<Three>();
    println!("{N} {} {}", variant_count::<Void>(), Count::<Option<u8>>::N);
    println!("{NAME} {}", name(&'x'));
    let v = type_ascribe!((1..4).map(|x| x * 2).collect(), Vec<u8>);
    println!("{v:?} {}", type_ascribe!(v[0].into(), u64));
    println!("{}", size_of::<Thin>());
}
