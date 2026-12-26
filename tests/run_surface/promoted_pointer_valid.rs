fn a(c: bool) -> &'static dyn Fn() { if c { print!("a"); } &|| () }
fn b(c: bool) -> &'static fn(fn(&str) -> usize) { if c { print!("a"); } &((|_| ()) as fn(_)) }
fn c(c: bool) -> &'static &'static () { if c { print!("a"); } &&() }
fn d(c: bool) -> impl std::ops::Deref<Target = impl Fn()> { if c { print!("a"); } &|| () }
fn e(c: bool) -> &'static impl Fn() { if c { print!("a"); } &|| () }
fn f<T: Default>(c: bool) -> &'static Option<T> { if c { print!("a"); } &None }
fn g() -> &'static dyn Fn() { &|| () }
fn h() -> &'static fn() { &((|| ()) as fn()) }
fn i() -> &'static impl std::ops::Deref<Target = impl Sized> { &&() }
fn main() {}
