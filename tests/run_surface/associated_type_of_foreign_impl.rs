// A trait of another crate for an associated type that may be the parameter itself: a warning, if a type of this crate comes behind it.
trait Same { type Output; }
impl<T> Same for T { type Output = T; }
trait Other { type Out; }
impl Other for u8 { type Out = u16; }
#[derive(Debug)]
struct Local<T>(T);
impl<T: Copy + Into<u64>> PartialEq<Local<T>> for <T as Same>::Output {
    fn eq(&self, o: &Local<T>) -> bool { let (a, b): (u64, u64) = ((*self).into(), o.0.into()); a == b }
}
impl<T: Other> PartialOrd<Wide<T>> for Wide<T> { fn partial_cmp(&self, _: &Wide<T>) -> Option<std::cmp::Ordering> { None } }
struct Wide<T>(T);
impl<T> PartialEq for Wide<T> { fn eq(&self, _: &Wide<T>) -> bool { true } }
impl<T: Other> std::ops::Add<Wide<T>> for &<T as Other>::Out { type Output = T; fn add(self, o: Wide<T>) -> T { o.0 } }
struct Pair<T, U>(T, U);
impl<T: Copy> std::ops::Add<<T as Same>::Output> for Pair<T, u8> { type Output = T; fn add(self, o: T) -> T { o } }
fn main() {
    println!("{}", Pair('a', 1u8) + 'b');
    println!("{} {}", 7u8 == Local(7u8), 7u32 == Local(8u32));
    println!("{}", Wide(1u8) == Wide(2u8));
}
