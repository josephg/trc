// lifetime
pub fn e1<'a: 'a>(x: &'a u8) -> &'a u8 { x } pub fn l1<'a>(x: &'a u8) -> &'a u8 { x } pub fn l2<'a>(x: &'a u8, y: &'a u8) -> &'a u8 { x } pub fn s1(x: &'static u8) -> &'static u8 { x } pub fn n2<'a, 'b>(x: &'a &'b u8, y: &'b u8) -> &'a u8 { y } pub struct Sc<'a>(&'a u8); impl<'a> Sc<'a> { pub fn ge(x: &'a u8) -> &'a u8 { x } pub fn me(&self) -> &'a u8 { self.0 } } pub fn tk(f: fn(&u8) -> &u8) {}
struct Q<T>(T); impl<T: Copy> Q<T> { fn g(&self) -> T { self.0 } } fn a<'a>(x: &'a u8) -> &'static u8 { let f: fn(&Q<&'a u8>) -> &'static u8 = Q::g; f(&Q(x)) } //~ ERROR
fn main() {}
