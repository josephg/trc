use lab::*; struct B<T>(T); trait Conv<T> { fn conv(self) -> T; } impl Conv<u16> for u8 { fn conv(self) -> u16 { self as u16 + 300 } } impl Conv<String> for u8 { fn conv(self) -> String { String::from("s") } }
impl<T> B<T> { fn to<U>(self) -> B<U> where T: Conv<U> { B(self.0.conv()) } fn zip<U>(self, o: U) -> (T, U) { (self.0, o) } }
fn main() { let a = B(1u8).to::<u16>(); show!(a.0); let b: B<String> = B(2).to(); show!(b.0); let (x, y) = B('c').zip(4); show!(x, y); let s: String = 5u8.conv(); show!(s); }
