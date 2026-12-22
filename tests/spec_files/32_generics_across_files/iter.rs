pub trait Iter { type Item; fn next(&mut self) -> Self::Item; fn done(&self) -> bool; }
pub struct Count { pub at: i64, pub to: i64 }
impl Iter for Count { type Item = i64; fn next(&mut self) -> i64 { self.at += 1; self.at } fn done(&self) -> bool { self.at >= self.to } }
pub fn fold<I: Iter, A, F: Fn(A, I::Item) -> A>(mut i: I, mut a: A, f: F) -> A { while !i.done() { a = f(a, i.next()); } a }
