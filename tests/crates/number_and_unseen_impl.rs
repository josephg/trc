// `value` compares numbers with a type of its own. `clock` has never heard of it: there `8 > per(..)` says what `per`
// gives, also when the body is read once more for `main`, which uses both. And `==` alone being told of another type
// says nothing of `<` (time together with serde_json, askalono).
//@ clock.rs
pub trait Per: Sized { fn per() -> Self; }
impl Per for u8 { fn per() -> u8 { 60 } }
impl Per for i8 { fn per() -> i8 { 60 } }
pub fn per<T: Per>() -> T { T::per() }
#[inline]
pub fn carry(x: i8) -> (i8, bool) { if x >= per() { (x - per::<i8>(), true) } else { (x, x == per()) } }
pub fn carry_of<T>(x: u8, _: T) -> bool { x == per() || x < per() }
//@ value.rs
pub struct Value(pub i64);
impl PartialEq<Value> for i8 { fn eq(&self, o: &Value) -> bool { *self as i64 == o.0 } }
impl PartialEq<Value> for u8 { fn eq(&self, o: &Value) -> bool { *self as i64 == o.0 } }
impl PartialEq<Value> for u32 { fn eq(&self, o: &Value) -> bool { *self as i64 == o.0 } }
//@ main.rs: clock value
use value::Value;
fn main() {
    println!("{:?} {:?}", clock::carry(61), clock::carry(5));
    println!("{} {}", clock::carry_of(60, 'c'), clock::carry_of(61, "s"));
    let few = (0.8f32 * 10.0) as _;
    println!("{} {}", 7u32 < few, 7u32 == Value(7));
}
//@ expected
(1, true) (5, false)
true false
true true
