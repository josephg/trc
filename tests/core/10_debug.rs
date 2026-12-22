// `Debug` as a bound. There is no formatting yet.
use std::fmt::Debug;
#[derive(Debug, Clone, Copy, PartialEq)] struct A(u8);
#[derive(Debug)] struct Other { x: [u8; 4], z: fn(i32) -> i32, w: &'static str, o: Option<u8>, r: Result<A, ()> }
#[derive(Debug)] enum G<T> { A(T), B }
fn id(x: i32) -> i32 { x }
fn show<T: Debug>(t: T) -> T { t }
fn main() {
    let r: Result<u8, Other> = Ok(1); if r.unwrap() != 1 { panic!(); }
    let r: Result<u8, G<(A, &str)>> = Ok(2); if r.expect("no") != 2 { panic!(); }
    let r: Result<G<A>, A> = Err(A(3)); if r.unwrap_err() != A(3) { panic!(); }
    let o = show(Other { x: [1; 4], z: id, w: "w", o: Some(1), r: Ok(A(1)) }); if (o.z)(o.x[0] as i32) != 1 || o.w.len() != 1 || o.o != Some(1) || o.r != Ok(A(1)) { panic!(); }
    match show(G::A(4)) { G::A(4) => {} _ => panic!() } show(G::B::<u8>); show(&[1u8, 2][..]); show(0..3);
    let r: Result<u8, A> = Err(A(1)); r.unwrap();
}
