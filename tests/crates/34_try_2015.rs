// Edition 2015 and 2018: `try!`; in 2015 `try`, `async` and `await` are names.
//@ a.rs: ; --edition 2015
pub struct E(pub i64);
impl From<u8> for E { fn from(x: u8) -> E { E(x as i64) } }
pub fn f(r: Result<i64, u8>) -> Result<i64, E> { let v = try!(r); Ok(v + 1) }
pub fn try(async: i64) -> i64 { let await = async; await + 1 }
pub mod async { pub fn g() -> i64 { ::try(5) } }
mod own { macro_rules! try { ($e:expr) => { 7 } } pub fn h() -> i64 { try!(8) } }
pub fn h() -> i64 { own::h() }
#[macro_export] macro_rules! t { ($e:expr) => { try!($e) } }
#[macro_export] macro_rules! name { ($i:ident) => { stringify!($i) } }
//@ b.rs: a; --edition 2018
pub fn f(r: Result<i64, u8>) -> Result<i64, a::E> { Ok(r#try!(r) + 2) }
pub fn g() -> i64 { a::r#try(1) + a::r#async::g() }
//@ main.rs: a b io
fn n(r: Result<i64, a::E>) { io::n(match r { Ok(v) => v, Err(a::E(e)) => -e }) }
fn t(r: Result<i64, u8>) -> Result<i64, a::E> { Ok(a::t!(r)) }
fn main() { n(a::f(Ok(1))); n(a::f(Err(2))); n(b::f(Ok(3))); n(b::f(Err(4))); io::n(b::g()); io::n(a::h()); n(t(Ok(5))); n(t(Err(6))); io::s(a::name!(r#try)); }
//@ expected
2
-2
5
-4
8
7
5
-6
r#try