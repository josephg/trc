// `==` with something on the left whose type is known only later, and is no number.
#[derive(Clone, Copy, Debug, Eq, PartialEq)] pub enum Er { A, B, C(u32) }
trait Fr<S> { type Output; fn cast(s: S) -> Self::Output; }
impl Fr<f64> for u8 { type Output = Result<u8, Er>; #[inline(never)] fn cast(x: f64) -> Result<u8, Er> { Err(if x == 0. { Er::A } else if x == 1. { Er::B } else if x > 9. { Er::C(x as u32) } else { return Ok(x as u8) }) } }
impl Fr<f32> for u8 { type Output = Result<u8, Er>; fn cast(x: f32) -> Result<u8, Er> { Ok(x as u8) } }
impl Fr<i32> for u8 { type Output = u64; fn cast(x: i32) -> u64 { x as u64 } }
impl Fr<u64> for u8 { type Output = u64; fn cast(x: u64) -> u64 { x + 1 } }
fn u8<S>(x: S) -> <u8 as Fr<S>>::Output where u8: Fr<S> { <u8 as Fr<S>>::cast(x) }
struct Own(String);
impl PartialEq<str> for Own { fn eq(&self, o: &str) -> bool { self.0 == o } }
impl PartialEq<Option<u8>> for Own { fn eq(&self, o: &Option<u8>) -> bool { o.is_none() } }
fn main() {
    println!("{} {}", u8(1.0f64) == Err(Er::B), u8(1.0) == Err(Er::B));
    println!("{} {}", u8(0.0) == Err(Er::B), u8(12.5) != Err(Er::C(12)));
    let x = u8(1.0); println!("{} {}", x == Err(Er::B), x == Err(Er::A));
    let y = [u8(40.0), u8(1.0)]; println!("{} {:?}", y[0] == Err(Er::C(40)), y);
    let z = (1, u8(0.0)); println!("{}", z.1 == Err(Er::A));
    assert_eq!(u8(1.0), Err(Er::B)); assert_ne!(u8(1.0), Err(Er::C(1)));
    println!("{} {}", u8(5) == 5u64, u8(5) == u8(5));
    println!("{} {}", Own("a".into()) == *"a", Own("a".into()) == None);
}
