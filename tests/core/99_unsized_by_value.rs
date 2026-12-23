#![feature(tuple_trait, unsized_fn_params, fn_traits, unboxed_closures)]
trait Ext { fn into_len(self, n: &mut usize); }
impl Ext for [&str] { fn into_len(self, n: &mut usize) { *n += self.len(); for x in &self { *n += x.len(); } } }
impl Ext for str { fn into_len(self, n: &mut usize) { *n += self.len(); } }
fn by(b: Box<[&str]>, n: &mut usize) { (*b).into_len(n); }
struct W<F: ?Sized>(Box<F>);
impl<A: std::marker::Tuple, F: FnOnce<A> + ?Sized> FnOnce<A> for W<F> { type Output = F::Output; extern "rust-call" fn call_once(self, a: A) -> F::Output { <F as FnOnce<A>>::call_once(*self.0, a) } }
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn main() {
    let mut n = 0; by(vec!["a", "bcd"].into_boxed_slice(), &mut n); println!("{n}");
    let s: Box<str> = "hello".into(); (*s).into_len(&mut n); println!("{n}");
    let d = D(1);
    let w: W<dyn FnOnce(i32) -> i32> = W(Box::new(move |x| { println!("in {}", d.0); x + 1 }));
    println!("{}", w(4));
    let d = D(2);
    let w = W(Box::new(move |x: i32| { let _e = &d; x + 1 }));
    println!("{}", w(5));
    let w: W<dyn FnOnce(String, u8) -> String> = W(Box::new(move |s, b| format!("{s}{b}")));
    println!("{}", w("x".into(), 3));
}
