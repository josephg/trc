// Closures whose operands get their types late, between others: a later reading of the body has other type variables.
use std::ops::{Add, Mul};
struct B<T>(T); impl<S, T: Iterator<Item = S>> Iterator for B<T> { type Item = S; fn next(&mut self) -> Option<S> { self.0.next() } }
#[derive(Clone, Copy, Debug, PartialEq)] struct V(i32, i32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1) } }
impl Mul<i32> for V { type Output = String; fn mul(self, o: i32) -> String { format!("{}*{o}", self.0) } }
fn main() {
    other25();
    other39();
    other53();
    let v = [1, 2, 3];
    let wrap = |i: B<_>| { assert_eq!(i.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    wrap(B(v.iter()));
    let f = |x| { let y = x * 2; y + 1 }; let r: i32 = f(&3); println!("{r}");
    let c = |a, b| a < b; c(&1, &2);
    let g = |a, b| a + b; println!("{:?}", g(V(1, 2), V(3, 4)));
    let h = |a| a * 3; println!("{}", h(V(5, 0)).len());
    let k = |a, b| (a - b) << 1; println!("{}", k(&9u8, &2));
    let m = |a, b| a * b; println!("{}", m(2.5, 2.0));
    let n = |a| a * 2; println!("{}", n(4u8));
}
fn other25() {
    let v = [1, 2, 3];
    let wrap = |i: B<_>| { assert_eq!(i.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    let c = |a, b| a < b; c(&1, &2);
    wrap(B(v.iter()));
    let f = |x| { let y = x * 2; y + 1 }; let r: i32 = f(&3); println!("{r}");
    let g = |a, b| a + b; println!("{:?}", g(V(1, 2), V(3, 4)));
    let h = |a| a * 3; println!("{}", h(V(5, 0)).len());
    let k = |a, b| (a - b) << 1; println!("{}", k(&9u8, &2));
    let m = |a, b| a * b; println!("{}", m(2.5, 2.0));
    let n = |a| a * 2; println!("{}", n(4u8));
}
fn other39() {
    let v = [1, 2, 3];
    let wrap = |i: B<_>| { assert_eq!(i.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    wrap(B(v.iter()));
    let t = |a, b| a + b; t(V(1, 1), V(1, 2));
    let f = |x| { let y = x * 2; y + 1 }; let r: i32 = f(&3); println!("{r}");
    let g = |a, b| a + b; println!("{:?}", g(V(1, 2), V(3, 4)));
    let h = |a| a * 3; println!("{}", h(V(5, 0)).len());
    let k = |a, b| (a - b) << 1; println!("{}", k(&9u8, &2));
    let m = |a, b| a * b; println!("{}", m(2.5, 2.0));
    let n = |a| a * 2; println!("{}", n(4u8));
}
fn other53() {
    let v = [1, 2, 3];
    let wrap = |i: B<_>| { assert_eq!(i.map(|x| x * 2).collect::<Vec<_>>(), vec![2, 4, 6]); };
    wrap(B(v.iter()));
    let f = |x| { let y = x * 2; y + 1 }; let r: i32 = f(&3); println!("{r}");
    let g = |a, b| a + b; println!("{:?}", g(V(1, 2), V(3, 4)));
    let mut z = Vec::new(); z.push(1u8);
    let h = |a| a * 3; println!("{}", h(V(5, 0)).len());
    let k = |a, b| (a - b) << 1; println!("{}", k(&9u8, &2));
    let m = |a, b| a * b; println!("{}", m(2.5, 2.0));
    let n = |a| a * 2; println!("{}", n(4u8));
}
