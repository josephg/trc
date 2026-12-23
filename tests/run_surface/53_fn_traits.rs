// The `Fn` traits: implemented for types of the program, and their methods called on closures, fns and objects.
#![feature(unboxed_closures, fn_traits, tuple_trait)]
#![allow(dead_code, unused, incomplete_features)]
mod a {
    struct Add(i32);
    impl FnOnce<(i32,)> for Add { type Output = i32; extern "rust-call" fn call_once(self, args: (i32,)) -> i32 { self.0 + args.0 + 1000 } }
    impl FnMut<(i32,)> for Add { extern "rust-call" fn call_mut(&mut self, args: (i32,)) -> i32 { self.0 += 1; self.0 + args.0 + 100 } }
    impl Fn<(i32,)> for Add { extern "rust-call" fn call(&self, (x,): (i32,)) -> i32 { self.0 + x } }
    fn once<F: FnOnce(i32) -> i32>(f: F, x: i32) -> i32 { f(x) }
    fn mt<F: FnMut(i32) -> i32>(mut f: F, x: i32) -> i32 { f(x); f(x) }
    fn sh<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 { f(x) + f(x) }
    fn dy(f: &dyn Fn(i32) -> i32) -> i32 { f(5) }
    fn dm(f: &mut dyn FnMut(i32) -> i32) -> i32 { f(5) }
    struct Two;
    impl FnOnce<(u8, u16)> for Two { type Output = u32; extern "rust-call" fn call_once(self, (a, b): (u8, u16)) -> u32 { a as u32 * 1000 + b as u32 } }
    struct Nil;
    impl FnOnce<()> for Nil { type Output = &'static str; extern "rust-call" fn call_once(self, _: ()) -> &'static str { "nil" } }
    fn n<R>(f: impl FnOnce() -> R) -> R { f() }
    pub fn main() {
        let a = Add(1);
        assert!(a(2) == 3 && (&a)(3) == 4 && (&&a)(4) == 5);
        assert!(sh(&a, 1) == 4);
        assert!(sh(Add(7), 1) == 16);
        assert!(once(&a, 1) == 2);
        assert!(once(Add(1), 1) == 1002);
        let mut b = Add(10);
        assert!(mt(&mut b, 1) == 113 && b.0 == 12);
        assert!(mt(Add(1), 1) == 104);
        assert!(dy(&a) == 6 && dm(&mut b) == 118);
        let c: Box<dyn Fn(i32) -> i32> = Box::new(Add(3)); assert!(c(1) == 4);
        let c: Box<dyn FnOnce(i32) -> i32> = Box::new(Add(3)); assert!(c(1) == 1004);
        assert!(Two(2, 7) == 2007);
        assert!(n(Nil) == "nil" && Nil() == "nil");
    }
}
mod b {
    use std::cell::Cell;
    struct D<'a>(&'a Cell<u32>, u32);
    impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() * 10 + self.1); } }
    impl FnOnce<(D<'_>, u8)> for D<'_> { type Output = u32; extern "rust-call" fn call_once(self, a: (D<'_>, u8)) -> u32 { let x = self.0.get(); x + a.1 as u32 } }
    fn go<'a, F: FnOnce(D<'a>, u8) -> u32>(f: F, d: D<'a>) -> u32 { f(d, 3) }
    fn apply<A, F: Fn<A>>(f: F, a: A) -> F::Output where A: std::marker::Tuple { f.call(a) }
    fn apply_mut<A: std::marker::Tuple, F: FnMut<A>>(f: &mut F, a: A) -> F::Output { f.call_mut(a) }
    fn apply_once<A: std::marker::Tuple, F: FnOnce<A>>(f: F, a: A) -> F::Output { f.call_once(a) }
    fn plus(a: u8, b: u8) -> u8 { a + b }
    pub fn main() {
        let c = Cell::new(0);
        assert!(D(&c, 1)(D(&c, 2), 5) == 5); let r = c.get(); assert!(r == 21, "{}", r); c.set(0);
        assert!(go(D(&c, 1), D(&c, 2)) == 3); assert!(c.get() == 21); c.set(0);
        let b: Box<dyn FnOnce(D, u8) -> u32> = Box::new(D(&c, 1)); assert!(b(D(&c, 2), 4) == 4); assert!(c.get() == 21); c.set(0);
        assert!(apply(plus, (1, 2)) == 3);
        let k = 7u8; assert!(apply(|a: u8, b: &str| a + k + b.len() as u8, (1, "ab")) == 10);
        let mut n = 0; assert!(apply_mut(&mut |a: u8| { n += a; n }, (4,)) == 4); assert!(n == 4);
        let s = D(&c, 5); assert!(apply_once(move |x: D| { s.1 + x.1 }, (D(&c, 6),)) == 11); let r = c.get(); assert!(r == 6, "{}", r);
        let f: fn(u8, u8) -> u8 = plus; assert!(apply(f, (3, 4)) == 7 && f.call((1, 1)) == 2 && Fn::call(&f, (2, 2)) == 4);
        assert!((|| 5u8).call(()) == 5);
        let g: &dyn Fn(u8) -> u8 = &|x| x + 1; assert!(g.call((1,)) == 2 && apply(g, (2,)) == 3);
        let h: Box<dyn Fn(u8) -> u8> = Box::new(|x| x + 1); assert!(h.call((1,)) == 2);
    }
}
mod c {
    use std::ops::Deref;
    struct S;
    impl<T: Copy> FnOnce<(T, T)> for S { type Output = [T; 2]; extern "rust-call" fn call_once(self, a: (T, T)) -> [T; 2] { [a.1, a.0] } }
    struct O;
    impl FnOnce<(u8,)> for O { type Output = u8; extern "rust-call" fn call_once(self, a: (u8,)) -> u8 { a.0 } }
    impl FnOnce<(u8, u8)> for O { type Output = u16; extern "rust-call" fn call_once(self, a: (u8, u8)) -> u16 { a.0 as u16 + a.1 as u16 } }
    struct W(fn(u8) -> u8);
    impl Deref for W { type Target = fn(u8) -> u8; fn deref(&self) -> &fn(u8) -> u8 { &self.0 } }
    struct R<'a>(&'a mut u32);
    impl FnOnce<(u32,)> for &mut R<'_> { type Output = u32; extern "rust-call" fn call_once(self, a: (u32,)) -> u32 { *self.0 += a.0; *self.0 } }
    impl FnMut<(u32,)> for &mut R<'_> { extern "rust-call" fn call_mut(&mut self, a: (u32,)) -> u32 { *self.0 += a.0 * 2; *self.0 } }
    fn from_fn(mut f: impl FnMut(u32) -> u32) -> [u32; 3] { [f(1), f(2), f(3)] }
    struct H; impl<'a> Fn<(&'a str,)> for H { extern "rust-call" fn call(&self, a: (&'a str,)) -> &'a str { &a.0[1..] } }
    impl<'a> FnMut<(&'a str,)> for H { extern "rust-call" fn call_mut(&mut self, a: (&'a str,)) -> &'a str { self.call(a) } }
    impl<'a> FnOnce<(&'a str,)> for H { type Output = &'a str; extern "rust-call" fn call_once(self, a: (&'a str,)) -> &'a str { self.call(a) } }
    fn hr<F>(f: F) -> usize where F: for<'a> Fn(&'a str) -> &'a str { f("abc").len() }
    pub fn main() {
        let [a, b] = S(1u8, 2); assert!(a == 2 && b == 1);
        assert!(O(3) == 3 && O(3, 4) == 7);
        assert!(W(|x| x + 1)(2) == 3);
        let mut n = 0; let r = from_fn(&mut R(&mut n)); assert!(r[2] == 12 && n == 12);
        assert!(hr(H) == 2 && H("xyz").len() == 2);
    }
}
mod d {
    use std::ops::{Add, Not};
    #[derive(Clone, Copy)] struct Z;
    impl Add<(u32, u32)> for Z { type Output = u32; fn add(self, r: (u32, u32)) -> u32 { r.0 * 10 + r.1 } }
    impl<T> Add<[T; 3]> for Z { type Output = T; fn add(self, r: [T; 3]) -> T { let [_, _, a] = r; a } }
    impl Not for Z { type Output = [u8; 3]; fn not(self) -> [u8; 3] { [1, 2, 3] } }
    pub fn main() { assert!(Z + (4, 5) == 45); assert!(Z + [7u64, 8, 9] == 9); assert!((!Z)[2] == 3); }
}
fn main() { a::main(); b::main(); c::main(); d::main(); }
