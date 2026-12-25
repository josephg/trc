// The operand of `-` and `!` may be known only from what comes later.
use std::ops::{Neg, Not};
#[derive(Copy, Clone, Default, Debug)] struct In(i32);
#[derive(Debug)] struct Out(i32);
impl Not for In { type Output = Out; fn not(self) -> Out { Out(self.0 + 7) } }
impl Neg for In { type Output = Vec<i32>; fn neg(self) -> Vec<i32> { vec![-self.0] } }
fn first<T: Default>() -> T { T::default() }
fn main() {
    let f = |i, a: &Vec<bool>| !a[i];
    println!("{}", f(0, &vec![true]));
    let g = |i, a: &[i32]| -a[i];
    println!("{}", g(1, &[3, i32::MIN + 1]));
    let x = Default::default();
    let y = !x;
    let _: In = x;
    let z: Out = y;
    println!("{z:?}");
    let x = first();
    let v = -x;
    let _: In = x;
    println!("{v:?} {}", v.len());
    let h = |a| !a;
    println!("{}", h(5u8));
    let k = |a| -a;
    println!("{}", k(2.5f32));
    let m = |a| -a;
    println!("{}", m(&7i64));
    let n = |a, b| if !a { b } else { -b };
    println!("{} {}", n(true, 1i128 << 100), n(false, 5));
}
