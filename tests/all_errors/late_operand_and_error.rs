// The left operand of an operator may be known only behind the closure that has it: a reference is one that has it by an impl.
use std::ops::{Add, Mul};
struct B<T>(T); impl<S, T: Iterator<Item = S>> Iterator for B<T> { type Item = S; fn next(&mut self) -> Option<S> { self.0.next() } }
#[derive(Clone, Copy, Debug, PartialEq)] struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
impl Mul<i32> for V { type Output = String; fn mul(self, o: i32) -> String { format!("{}*{o}", self.0) } }
fn main() {
    let v = [1, 2, 3];
    let wrap = |i: B<_>| { assert_eq!(i.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    wrap(B(v.iter()));
    let f = |x| { let y = x * 2; y + 1 }; let r: i32 = f(&3); println!("{r}");
    let g = |a, b| a + b; println!("{:?}", g(V(1, 2), V(3, 4)));
    let w = |x| x.len();
    let h = |a| a * 3; println!("{}", h(V(5, 0)).len());
    let k = |a, b| (a - b) << 1; println!("{}", k(&9u8, &2));
    let m = |a, b| a * b; println!("{}", m(2.5, 2.0));
    let n = |a| a * 2; println!("{}", n(4u8));
}
