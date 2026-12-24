// A value that is never there as an object, `!` compared, constants with `PhantomData` as patterns, and captures named like keywords.
use std::{convert::Infallible, error::Error, marker::PhantomData as P, rc::Rc};
fn a() -> Box<dyn Fn(i32) -> i32> { Box::new(|x| x + 1) }
fn b(n: i32) -> Result<i32, Box<dyn Error>> { if n > 3 { return Err(Box::new(panic!("no"))); } Ok(n) }
fn c(n: i32) -> Rc<dyn std::fmt::Debug> { match n { 1 => Rc::new(1), 2 => Rc::new(unreachable!()), _ => Rc::new("x") } }
fn d(_: &dyn Error) {} fn e() { d(&todo!()) }
fn f(b: bool) -> Box<dyn Error> { if b { "a".into() } else { Box::new(todo!()) } }
fn eq<T: Eq + Ord>(a: &[T], b: &[T]) -> bool { a == b && a.iter().max() == b.iter().max() }
struct N; #[derive(PartialEq, Eq, Default)] struct F { a: P<N>, b: u8 } const C: F = F { a: P, b: 0 }; const D: P<N> = P;
fn main() {
    println!("{} {:?} {:?} {:?} {}", a()(1), b(1).unwrap(), c(1), c(3), f(true)); if false { e() }
    println!("{} {}", u8::try_from(3u8) == Ok(3), eq::<Result<u8, Infallible>>(&[Ok(1)], &[Ok(2)]));
    match F::default() { C => println!("c"), _ => println!("d") } match P { D => println!("e") }
    let r#type = "a"; let r#fn = 3; println!("{type} {fn:>4} {0:fn$}", 1);
}
