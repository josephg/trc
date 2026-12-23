// A block that a call in a fn gives items of its own takes a number among the modules before those that are files.
mod a { macro_rules! m { ($b:block) => { { const fn f() -> i32 $b f() } } } #[path = "o"] pub mod inner { pub mod deep; } pub fn run() -> i32 { let x = { { fn g() -> i32 { 1 } g() } }; x + m!({ 3 }) } }
mod b { macro_rules! i { ($($t:tt)*) => { $($t)* } } i! { pub fn two() -> i32 { 2 } } }
mod c;
mod d { pub mod e; }
fn main() { println!("{} {} {} {} {}", a::run(), b::two(), c::three(), d::e::four(), a::inner::deep::five()); }
