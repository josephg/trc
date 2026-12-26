// `include!`, `include_str!`, `include_bytes!`, `env!`, `option_env!`: relative to the file with the call; bodies of a library, which are compiled with the program, have what was
// there when the library was. `hard`, `expr`: only expanding the body shows which file it is.
//@ env
DERUST_V=1.2
DERUST_X=a\b
//@ low/lib.rs: ; --crate-name low
pub fn n<T>(_: T) -> i64 { include!("n.rs") } pub fn v<T>(_: T) -> &'static str { env!("DERUST_V") }
macro_rules! f { ($p:literal) => { include_str!(concat!("../", $p)) } } pub fn far<T>(_: T) -> usize { f!("sub/t.txt").len() }
//@ low/n.rs
5
//@ other.rs: low
pub fn o() -> i64 { low::n(0) + 1 }
//@ l.rs: low
pub const S: &str = include_str!("sub/t.txt");
pub fn gen<T>(_: T) -> (&'static str, &'static [u8]) { (include_str!(concat!("sub", "/t.txt")), include_bytes!("sub/t.txt",)) }
macro_rules! f { ($p:literal) => { include_bytes!(concat!("sub/", $p)) } }
pub fn hard<T>(_: T) -> usize { f!("t.txt").len() }
pub fn var<T>(_: T) -> (Option<&'static str>, Option<&'static str>) { (option_env!("DERUST_X"), option_env!("DERUST_NOPE")) }
macro_rules! e { ($p:literal) => { include!($p) } }
pub fn expr<T>(_: T) -> i32 { e!("sub/two.rs") }
#[macro_export] macro_rules! ver { () => { env!("DERUST_V") } }
pub fn p() -> i64 { low::n(1) }
//@ sub/t.txt
"quoted" \ ü
//@ sub/two.rs
// alone
1 + 1
//@ sub/e.rs
x + { let y = 2; y * x }
//@ sub/items.rs
mod deep_mod; pub fn it() -> i64 { deep_mod::d() + include!("e2.rs") } pub mod inner { pub mod m2; }
macro_rules! mm { () => { 1000 } }
//@ sub/e2.rs
line!() as i64 * 7
//@ sub/deep_mod.rs
pub fn d() -> i64 { 5 }
//@ sub/inner/m2.rs
pub fn q() -> i64 { 60 + include!("../e2.rs") }
//@ sub/set.rs
{ static SET: Option<[&str; 2]> = Some(["a", "b"]); fn len() -> usize { 3 } struct N(usize); if len() > 4 { let _ = N(1).0; } &SET }
//@ gone
sub/t.txt low/n.rs
//@ env
DERUST_X=no
DERUST_NOPE=yes
//@ main.rs: l other low io
include!("sub/items.rs");
mod again { include!("sub/items.rs"); }
const N: usize = include_bytes!("sub/two.rs").len();
static B: &[u8; N] = include_bytes!("sub/two.rs");
macro_rules! f { ($p:literal) => { include!(concat!("sub/", $p, ".rs")) } }
fn p(s: Option<&str>) { match s { Some(s) => { io::s(s); io::s("\n"); } None => io::s("none\n") } }
fn main() {
    let x = 10;
    io::n(include!("sub/e.rs")); io::n(it() + again::it()); io::n(N as i64 + B[3] as i64); io::s(include_str!("sub/two.rs"));
    io::n(inner::m2::q() + again::inner::m2::q()); io::n(mm!());
    p(option_env!("DERUST_X")); p(option_env!("DERUST_NOWHERE")); p(Some(env!("DERUST_V", "not set"))); p(Some(l::ver!()));
    io::n(include!(concat!("sub", "/set.rs")).as_ref().map_or(0, |s| s.iter().filter(|x| **x == "b").count()) as i64);
    let y = f!("two"); io::n(y);
    io::s(l::S); io::s(l::gen(1).0); io::n(l::gen(1).1[10] as i64); io::n(l::hard(1u8) as i64); io::n(l::expr(3) as i64); let v = l::var(1); p(v.0); p(v.1);
    io::s(concat!(include_str!("sub/two.rs"), env!("DERUST_V"), 1)); io::s("\n");
    io::n(other::o()); io::n(l::p()); io::s(low::v(1)); io::n(low::far(1) as i64);
}
//@ expected
30
24
112
// alone
1 + 1
134
1000
no
none
1.2
1.2
1
2
"quoted" \ ü
"quoted" \ ü
32
14
2
a\b
none
// alone
1 + 1
1.21
6
5
1.214
