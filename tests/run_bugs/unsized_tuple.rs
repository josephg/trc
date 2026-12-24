// The last type of a tuple may have no size. Nothing makes such a value but a cast of its address.
use std::fmt::Debug;
use std::mem::{align_of_val, size_of_val, transmute};
trait Foo { fn foo() -> i32 { 3 } }
trait Baz {}
struct Bar;
impl Foo for (Bar, dyn Baz) {}
struct Tail { a: u8, t: (u16, [u8]) }
struct Loud(i32);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
fn len(x: &(u8, [u8])) -> usize { x.1.len() }
fn main() {
    println!("{}", <(Bar, dyn Baz) as Foo>::foo());
    let a: &[u8; 5] = &[1, 2, 3, 4, 5];
    let t: &(u8, [u8]) = unsafe { transmute(&a[..4]) };
    println!("{} {:?} {} {} {}", t.0, &t.1, len(t), size_of_val(t), align_of_val(t));
    #[repr(C)] struct Two(u8, u64);
    let v = Two(6, 77);
    let d: &dyn Debug = &v.1;
    let (_, vt): (usize, usize) = unsafe { transmute(d) };
    let t: &(u8, dyn Debug) = unsafe { transmute((&v, vt)) };
    println!("{} {:?} {} {}", t.0, &t.1, size_of_val(t), align_of_val(t));
    println!("{} {}", std::mem::size_of::<&(u8, str)>(), std::mem::size_of::<&Tail>());
    let b: Box<(Loud, [Loud])> = unsafe { let b: Box<[Loud]> = vec![Loud(1), Loud(2), Loud(3)].into(); let (p, n): (usize, usize) = transmute(b); transmute((p, n - 1)) };
    println!("{} {}", b.0.0, b.1[1].0);
}
