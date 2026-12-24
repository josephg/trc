// Alternatives that bind alike, and `use` in bodies next to variables and type parameters of the same name.
mod x { pub struct Y(pub u8); }
#[allow(non_snake_case)] mod T { pub fn one() -> u8 { 1 } }
enum E { A(u8, u16), B { a: u8, b: u16 }, C { a: u8 } }
struct G<T: ?Sized>(u8, std::marker::PhantomData<T>);
impl<T: ?Sized> Drop for G<T> { fn drop(&mut self) { println!("drop {}", self.0); } }
struct H<T>(T);
impl<T> Drop for H<T> { fn drop(&mut self) { println!("drop"); } }
fn sum(e: &mut E) -> u16 {
    if let E::A(ref mut a, _) | E::B { ref mut a, .. } | E::C { a: ref mut a } = *e { *a += 1; }
    match e { E::A(a, b) | E::B { a, b } => *a as u16 + *b, E::C { a } => *a as u16 }
}
fn local(x: u8) -> u8 {
    use x::Y;
    use self::x::{self as z};
    Y(x).0 + z::Y(1).0
}
fn param<Q>(_: Q) -> u8 { use T::one; enum R { S } use R::S; one() + S as u8 }
fn main() {
    let (Ok(mut a) | Err(mut a)) = Ok::<u8, u8>(1);
    a += 1;
    println!("{a} {} {} {}", sum(&mut E::A(1, 2)), sum(&mut E::B { a: 3, b: 4 }), sum(&mut E::C { a: 5 }));
    println!("{} {}", local(4), param(1));
    let _ = G::<str>(3, std::marker::PhantomData);
    let _ = H(1);
}
