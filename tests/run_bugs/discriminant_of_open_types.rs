// `discriminant_value` of what has parts whose type shows only later, as `7.0`: its result was passed on as if it was in memory, and an argument was missing.
#![feature(core_intrinsics, discriminant_kind, repr128)]
use std::intrinsics::discriminant_value;
#[inline(never)] fn byte(v: u8) -> u8 { v }
#[inline(never)] fn word(v: isize) -> isize { v }
#[inline(never)] fn short(a: u16, b: u8, c: u16) -> (u16, u8, u16) { (a, b, c) }
#[repr(u16)] enum Tagged<T> { #[allow(dead_code)] A(T) = 300, B(T) = 700 }
#[repr(u128)] enum Large<T> { A(T) = 1 << 100 }
fn of<T>(v: &T) -> <T as std::marker::DiscriminantKind>::Discriminant { discriminant_value(v) }
fn main() {
    println!("{} {} {} {}", byte(discriminant_value(&7.0)), byte(discriminant_value(&7)), byte(discriminant_value(&[7, 77])), byte(discriminant_value(&(7, 7.5, 777))));
    println!("{} {} {}", word(discriminant_value(&Some(7.0))), word(discriminant_value(&None::<u8>)), word(discriminant_value(&Ok::<_, ()>([7]))));
    println!("{:?}", short(discriminant_value(&Tagged::B(1.5)), discriminant_value(&2.5), discriminant_value(&Tagged::A([1]))));
    println!("{} {} {}", byte(of(&7.0)), word(of(&Some(7))), short(of(&Tagged::B(7)), of(&()), 1).0);
    println!("{}", discriminant_value(&Large::A(7.0)));
    let x = discriminant_value(&1.0); let y: u8 = x; println!("{y}");
}
