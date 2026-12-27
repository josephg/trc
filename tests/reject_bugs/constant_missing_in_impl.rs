// An impl lacks a constant that the program uses, as a length, in a pattern, as a discriminant: only the impl is wrong.
trait Sized8 {
    const LEN: usize;
    const DOUBLE: usize = Self::LEN * 2;
}
impl Sized8 for u8 {} //~ ERROR not all trait items implemented, missing: `LEN`
struct Wrapper<T>(T);
impl<T: Sized8> Sized8 for Wrapper<T> {} //~ ERROR not all trait items implemented, missing: `LEN`
#[repr(usize)]
enum Kind {
    One = <u8 as Sized8>::LEN,
}
fn generic<T: Sized8>() -> usize {
    T::LEN + T::DOUBLE
}
fn main() {
    let list = [0; <u8 as Sized8>::LEN];
    match list.len() {
        <Wrapper<u8> as Sized8>::LEN => {}
        <u8 as Sized8>::DOUBLE => {}
        _ => {}
    }
    println!("{} {}", generic::<Wrapper<u8>>(), Kind::One as usize);
}
