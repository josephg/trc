// Nobody can add an impl of a trait that the compiler itself answers for, so a blanket impl over it leaves other types free.
#![feature(tuple_trait, try_blocks)]
use std::marker::Tuple;
trait Foo { fn n(&self) -> i32; }
impl<T> Foo for T where T: Tuple { fn n(&self) -> i32 { 1 } }
impl Foo for i32 { fn n(&self) -> i32 { *self } }
// What a `try` block gives may be known only behind it.
fn half(x: Option<i32>) -> Option<i32> { let r = try { x? / 2 }; r }
fn main() {
    println!("{} {}", (1, "a").n(), 5.n());
    match try {} { Err(()) => println!("err"), Ok(()) => println!("ok") }
    let v = match 1 { 1 => try { String::from("a") }, _ => Err::<String, i32>(3) }; println!("{v:?}");
    if let Some(s) = (try { vec![1, 2] }) { let s: Vec<u8> = s; println!("{s:?}"); }
    println!("{:?} {:?}", half(Some(8)), half(None));
}
