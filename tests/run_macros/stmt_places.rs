// A `$s:stmt` is a statement, with braces also the last one of a block, but no expression by itself: see reject_macros/stmt_*.rs.
macro_rules! m { ($s:stmt) => { $s } }
macro_rules! block { ($s:stmt) => { { $s } } }
macro_rules! on { ($s:stmt) => { m!($s) } }
macro_rules! through { ($($t:tt)*) => { m! { $($t)* } } }
macro_rules! branch { ($s:stmt) => { if true { $s } else { 3 } } }
fn say(n: i32) { println!("{n}"); }
fn last() -> i32 { m! { 3 } }
fn first() -> i32 { m!(return 4); 5 }
fn main() {
    m! { say(1) }
    on!(say(2)); through!(say(3));
    if true { m! { say(4) } } else { m! { say(5) } }
    match 1 { _ => { m!(say(6)); } }
    let f = || { m! { say(7) } };
    block!(f());
    let x = last() + first() + branch!(40);
    println!("{x}");
}
