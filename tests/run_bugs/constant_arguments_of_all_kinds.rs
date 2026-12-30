// Constant arguments that are trees: enums with and without a niche, references, slices, text, arrays, tuples, `u128`.
#![feature(adt_const_params, unsized_const_params)]
#![allow(incomplete_features)]
use std::marker::ConstParamTy;

#[derive(PartialEq, Eq, Clone, Copy, Debug, ConstParamTy)]
enum May<T> { Not, Is(T) }

#[derive(PartialEq, Eq, Clone, Copy, Debug, ConstParamTy)]
enum Shape { Dot, Line(u8, i32), Named { name: &'static str, wide: u128 } }
#[derive(PartialEq, Eq, Clone, Copy, Debug, ConstParamTy)]
struct All { near: May<bool>, far: May<&'static [u16]>, both: (char, [i8; 3]), inner: May<May<bool>>, shape: Shape }

struct S<const A: All>;
impl<const A: All> S<A> { fn get(&self) -> All { A } fn far(&self) -> usize { match A.far { May::Is(l) => l.len(), May::Not => 0 } } }
fn shape<const X: Shape>() -> Shape { X }
fn text<const T: &'static str>() -> &'static str { T }
fn same<const A: All>(_: S<A>, _: S<A>) -> bool { true }

const ONE: All = All { near: May::Is(true), far: May::Is(&[1, 2, 65535]), both: ('é', [-1, 0, 127]), inner: May::Is(May::Not), shape: Shape::Line(9, -70000) };
const TWO: All = All { near: May::Not, far: May::Not, both: ('a', [1; 3]), inner: May::Not, shape: Shape::Named { name: "x y", wide: u128::MAX - 1 } };

fn main() {
    println!("{:?} {}", S::<ONE>.get(), S::<ONE>.far());
    println!("{:?} {}", S::<TWO>.get(), S::<TWO>.far());
    println!("{:?} {:?} {:?}", shape::<{ Shape::Dot }>(), shape::<{ Shape::Line(1, 2) }>(), shape::<{ Shape::Named { name: "", wide: 1 << 100 } }>());
    println!("{:?} {:?}", text::<"a text">(), text::<"">());
    println!("{}", same(S::<ONE>, S::<{ All { near: May::Is(true), ..ONE } }>));
    println!("{}", S::<ONE>.get() == ONE && S::<TWO>.get() == TWO);
}
