//@ a.rs
pub trait T {}
pub trait U<X> {}
pub struct S;
impl T for S {}
#[macro_export] macro_rules! one { () => { 1 } }
#[macro_export] macro_rules! two { () => { 2 } }
//@ main.rs: a io
// Nobody else can implement these for a type of this crate; a list for macro_use, also in two places.
#[macro_use(one)] #[macro_use(two)] extern crate a;
struct Own;
trait M { fn m(&self) -> i64; }
impl<X: a::T> M for X { fn m(&self) -> i64 { 1 } }
impl M for Own { fn m(&self) -> i64 { 2 } }
trait N { fn n(&self) -> i64; }
impl<X: Copy> N for X { fn n(&self) -> i64 { 3 } }
impl N for Own { fn n(&self) -> i64 { 4 } }
trait O { fn o(&self) -> i64; }
impl<X: a::U<Own>> O for X { fn o(&self) -> i64 { 5 } }
impl O for i32 { fn o(&self) -> i64 { 6 } }
fn main() { io::n(a::S.m()); io::n(Own.m()); io::n(1u8.n()); io::n(Own.n()); io::n(1i32.o()); io::n(one!() + two!()); }
//@ expected
1
2
3
4
6
3
