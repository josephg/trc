#![deny(unused_parens, unused_mut, unreachable_code)]
#![allow(dead_code)]
type Plain = fn(&'static u8);
fn list(_: Option<(for<'a> fn(&'a u8))>) {} //~ ERROR
fn result() -> (u8) { 1 } //~ ERROR
trait Tr {}
impl Tr for Plain {}
// What a `where` is about may stand in parentheses.
fn bound() where (for<'a> fn(&'a u8)): Sized {}
fn both(_: &(dyn Fn() + Send), _: (u8,), _: Vec<(u8, u8)>) {}

async fn endless() -> ! { loop {} }
async fn behind() {
    endless().await;
    println!("never"); //~ ERROR
}
fn main() {
    let _a: [u8; (3)] = [0; 3]; //~ ERROR
    let mut late; //~ ERROR
    late = 1;
    println!("{late}");
    let mut twice;
    twice = 1;
    println!("{twice}");
    twice = 2;
    println!("{twice}");
    let mut through = &mut 0; //~ ERROR
    let _ = move || { *through = 1; };
    let mut boxed = Box::new(1);
    *boxed = 2;
    println!("{boxed}");
}
