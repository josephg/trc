// The length of `[x; n]` may name type parameters, unless its value depends on them.
#![allow(dead_code)]
use std::mem::size_of;
const fn eight<T>() -> usize {
    if false { size_of::<T>() } else { 8 }
}
trait Named { const LEN: usize; fn n() -> usize { 3 } }
struct Of<T>(T);
impl<T> Of<T> { const FOUR: usize = 4; }
fn pointers<T>(_: T) -> usize {
    let a = [0u8; size_of::<*mut T>()];
    let b = [1u16; eight::<T>() + 1];
    let c = [2u8; Of::<T>::FOUR];
    let d = [2u8; { type U = u8; size_of::<(U, &'static u8, *const [T; 3])>() }];
    a.len() * 1000 + b.len() * 100 + c.len() + d.len()
}
impl<T> Of<T> {
    fn own(&self) -> usize {
        [1u8; Self::FOUR * 2].len() + [0u8; size_of::<&T>()].len() + [0u8; size_of::<Option<Box<Self>>>()].len()
    }
}

fn copied<T: Copy>(_: T) -> usize {
    const fn three<T: Copy>() -> usize {
        3
    }
    [0; three::<T>()].len() + [0; <Of<T>>::PAIR].len() + [0; size_of::<Vec<T>>()].len()
}
impl<T: Clone> Of<T> {
    const PAIR: usize = 2;
}
fn main() {
    println!("{} {} {}", pointers("a"), Of('x').own(), copied(1u8));
}
