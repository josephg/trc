#![feature(sized_hierarchy)]
// `PointeeSized` and `MetaSized` take `Sized` away as `?Sized` does.
use std::marker::{MetaSized, PointeeSized};
struct A<T: MetaSized> { n: u8, t: T }
trait Named { fn name(&self) -> String; }
impl<T: PointeeSized> Named for *const T { fn name(&self) -> String { std::any::type_name::<Self>().into() } }
fn size<T>(t: &T) -> usize where T: MetaSized { std::mem::size_of_val(t) }
fn both(t: &(impl MetaSized + std::fmt::Debug)) -> String { format!("{t:?}") }
trait Has { type T: MetaSized; }
impl Has for () { type T = [u16]; }
fn of(x: &<() as Has>::T) -> usize { x.len() }
fn main() {
    let a: &A<[u8]> = &A { n: 1, t: [2, 3] };
    println!("{} {} {} {}", a.n, a.t.len(), size(a), size("abc"));
    println!("{} {} {}", (std::ptr::from_ref("x")).name(), both(&[1][..]), of(&[1, 2, 3]));
}
