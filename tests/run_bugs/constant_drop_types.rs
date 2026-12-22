// Constants without a value that needs drop, of a type that does.
#![allow(warnings)]
use std::cell::Cell; struct D(i32); extern "C" { fn putchar(c: i32) -> i32; } impl Drop for D { fn drop(&mut self) { unsafe { putchar(65 + self.0); } } }
fn main() { for _ in 0..2 {
    let mut a = None::<D>.or(Some(D(1))); None.replace(D(2)); let x = (None::<D>, 7).0.is_none(); assert!(x); let r = None::<D>.insert(D(3)).0; assert!(r == 3); let ref y = (None::<D>, 5); assert!(y.0.is_none() && y.1 == 5);
    let c = None::<Cell<i32>>.insert(Cell::new(1)).replace(4); assert!(c == 1); assert!(None::<Cell<i32>>.is_none()); let z = [None::<D>, None].iter().count(); assert!(z == 2); match (None::<D>, 1) { (ref q, _) => assert!(q.is_none()) }
    let v = [None::<D>, None][0].is_none(); assert!(v); let mut n = [None, Some(D(4))]; n[0] = Some(D(5)); let t = (None::<D>, 1); let u = t; (None::<D>, 2).0.replace(D(7)); unsafe { putchar(10); } } }
