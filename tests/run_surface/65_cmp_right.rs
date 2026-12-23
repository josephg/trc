// The right side of a comparison is borrowed too, whatever is on the left.
struct S(String2); struct String2(u8);
impl Drop for String2 { fn drop(&mut self) { unsafe { DROPS += 1; } } }
static mut DROPS: u32 = 0;
impl PartialEq<S> for i32 { fn eq(&self, o: &S) -> bool { *self == o.0.0 as i32 } }
impl PartialOrd<S> for i32 { fn partial_cmp(&self, o: &S) -> Option<std::cmp::Ordering> { self.partial_cmp(&(o.0.0 as i32)) } }
fn eats<T: Send>(x: &T) -> bool where i32: PartialEq<T> { 22_i32 == *x }
fn mk(x: u8) -> S { S(String2(x)) }
fn main() {
    let s = mk(22); let b = Box::new(mk(5)); let r = &s; let a = [mk(1), mk(2)];
    assert!(eats(&s) && !eats(&*b) && eats(&22));
    assert!(22 == s && 22 == *r && 5 == *b && 2 == a[1] && 3 > a[0] && 22 != a[0]);
    assert!(unsafe { DROPS } == 0);
    assert!(4 < mk(5) && 5 == mk(5));
    assert!(unsafe { DROPS } == 2);
    drop(s); assert!(unsafe { DROPS } == 3);
}
// What is on the right is not expected to be of the type of the left if only a bound says what that can be compared with.
#[allow(dead_code)] fn pair<T: PartialEq<(u8, u64)>>(x: T) -> bool { x == (6, 32) }
#[allow(dead_code)] fn opaque() -> impl PartialEq<(u8, u64)> { (6u8, 32u64) }
#[allow(dead_code)] const _: fn() = || assert!(pair((6, 32)) && opaque() == (6, 32));
