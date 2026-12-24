// A macro call without braces at the end of a block is an expression, also if it starts with a block. The borrow checker read it as statements.
macro_rules! shl { ($p:block) => { $p << 3 } }
macro_rules! sub { ($p:block) => { $p - 3 } }
macro_rules! and { ($p:block, $q:expr) => { $p & $q } }
macro_rules! lt { ($p:block) => { $p < 9 } }
macro_rules! two { ($p:block) => { let a = $p; println!("{}", a); } }
fn f() -> i32 { let _x = 1; shl!({ 5 }) }
fn g(x: i32) -> i32 { and!({ x }, x) }
fn h(s: String) -> bool { let n = s.len(); lt![{ n }] }
fn main() { println!("{} {} {}", f(), g(6), h("ab".into())); two!({ let _y = 2; shl![{ 30 }] }); let y = { sub![{ 30 }] }; println!("{y}"); }
