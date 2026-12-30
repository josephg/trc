// Items with one name in impls that no type fits both of.
use std::fmt::Display;
struct S<T, U = u8>(T, U);
trait Own { type Kind; }
impl Own for u8 { type Kind = (); }
impl Own for i8 { type Kind = u8; }
impl<T: Own<Kind = ()>> S<T, [u8; 1]> { fn which(&self) -> u8 { 1 } }
impl<T: Own<Kind = u8>> S<T, char> { fn which(&self) -> u8 { 2 } }
impl<T: Own> S<T, bool> { fn which(&self) -> u8 { 3 } }
impl S<u16, bool> { fn which(&self) -> u8 { 4 } }
impl<T: Display> S<Vec<T>> { fn which(&self) -> u8 { 5 } const C: u8 = 7; }
impl<T: Display> S<Option<T>> { fn which(&self) -> u8 { 6 } const C: u8 = 8; }
impl<T: Copy> S<&T> { fn which(&self) -> u8 { 9 } }
impl<T> S<&mut T> { fn which(&self) -> u8 { 10 } }
fn main() {
    println!("{} {} {} {}", S(1u8, [1u8]).which(), S(1i8, 'a').which(), S(1u8, true).which(), S(1u16, true).which());
    println!("{} {}", S(vec![1], 1u8).which(), S(Some(1), 1u8).which());
    println!("{} {}", <S<Vec<u8>>>::C, <S<Option<u8>>>::C);
    println!("{} {}", S(&1, 1u8).which(), S(&mut 1, 1u8).which());
}
