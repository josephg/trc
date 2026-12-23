// A method of an impl whose bounds do not hold is passed over, if a trait has one of that name.
struct W<T>(T); impl<'a, T> W<&'a T> { fn m(self) -> u8 { 1 } } trait Tr { fn m(self) -> u8; } impl<'a, T: ?Sized> Tr for W<&'a T> { fn m(self) -> u8 { 2 } }
struct V<T>(T); impl V<u8> { fn m(self) -> u8 { 3 } } impl<T> Tr for V<T> { fn m(self) -> u8 { 4 } }
struct X<T>(T); impl<T: Copy> X<T> { fn m(&self) -> u8 { 5 } } trait Tq { fn m(&self) -> u8; } impl<T> Tq for X<T> { fn m(&self) -> u8 { 6 } }
struct Y<'a, T: ?Sized>(&'a T); impl<T> Y<'_, T> where T: ?Sized + ToString { fn m(&self) -> u8 { 7 } } impl<T: ?Sized> Tq for Y<'_, T> { fn m(&self) -> u8 { 8 } }
struct Z<T>(T); impl<T: Iterator> Z<T> where T::Item: Copy { fn m(&self) -> u8 { 9 } } impl<T> Tq for Z<T> { fn m(&self) -> u8 { 10 } }
// Which one it is may depend on the type of a parameter of this fn.
fn g<T: Clone>(x: T) -> u8 { X(x).m() } fn h<T: Copy>(x: T) -> u8 { X(x).m() }
fn main() {
    println!("{} {}", W("s").m(), W(&1).m()); println!("{} {}", V(1u8).m(), V(1u16).m()); println!("{} {}", X(1).m(), X(String::new()).m());
    println!("{} {} {}", Y("s").m(), Y(&[1u8][..]).m(), Y(&1).m());
    println!("{} {} {}", Z(0..3).m(), Z(vec![String::new()].into_iter()).m(), Z(1).m());
    println!("{} {}", g(1), h(1)); let v = vec![X(1)]; println!("{:?}", v.iter().map(|x| x.m()).collect::<Vec<_>>());
}
