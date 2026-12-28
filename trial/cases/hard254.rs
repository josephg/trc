use lab::*; fn both<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C, a: A) -> C { g(f(a)) }
fn main() { let k = 3; show!(both(|x: u8| x + k, |y| (y, y as u32 * 2).1, 4)); let add = |a: i32| move |b: i32| a + b; show!(add(1)(2)); let h = add(10); show!(h(1), h(2)); }
