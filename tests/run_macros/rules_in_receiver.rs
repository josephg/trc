// `macro_rules!` in a block that a method is called on.
trait Me { fn me(&self) -> i32; } impl Me for i32 { fn me(&self) -> i32 { *self } }
fn f(b: i32) -> i32 { ({ macro_rules! m { () => { 1 } } b }).me() }
fn g(b: i32) -> i32 { { macro_rules! m { ($x:expr) => { $x + 1 } } m!(b) }.me() }
fn main() { if f(1) != 1 || g(1) != 2 || *&{ macro_rules! n { () => { 5 } } n!() } != 5 { panic!() } }
