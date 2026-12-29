// What a closure takes is told by a bound on a trait above which one of fns stands.
trait Map<A>: Fn(A) -> usize {}
impl<A, F: Fn(A) -> usize> Map<A> for F {}
trait Say: for<'a> FnMut(&'a str) {}
impl<F: for<'a> FnMut(&'a str)> Say for F {}
trait Deep: Map<Vec<u8>> {} impl<F: Map<Vec<u8>>> Deep for F {}
fn one(f: impl Map<String>) -> usize { f("abc".to_string()) }
fn two<F: Say>(mut f: F) { f("x"); f(&"yz".to_string()) }
fn deep(f: impl Deep) -> usize { f(vec![1, 2]) }
fn main() {
    println!("{}", one(|s| s.len()));
    let mut n = 0; two(|s| n += s.len()); println!("{n}");
    println!("{}", deep(|v| v.len() + 1));
}
