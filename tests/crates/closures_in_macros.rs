// A closure in a macro that is named by a path knows what is expected of it.
//@ a.rs:
#[macro_export] macro_rules! same { ($e:expr) => { $e } }
#[macro_export] macro_rules! again { ($e:expr) => { $crate::same!($e) } }
//@ main.rs: a io
trait P { fn to(&self) -> i64 { 7 } } impl P for i64 {} impl P for &i64 {}
fn b<T, F: Fn(&T) -> i64>(v: T, f: &F) -> i64 { f(&v) }
fn c<T, F: FnMut(T) -> i64>(v: T, f: &mut F) -> i64 { f(v) }
fn main() {
    io::n(c(1i64, a::same!(&mut (|x| x.to())))); io::n(c(1i64, ::a::again!(&mut |x| x.to()))); io::n(b(1i64, a::again!(&|x| x.to() + 1)));
    io::n(Some(2i64).map(a::same!(|x| x.pow(2))).unwrap());
}
//@ expected
7
7
8
4
