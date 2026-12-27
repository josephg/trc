// An impl whose header has an error has no items. What was read as these were items of other impls, or there was nothing.
use std::ops::{Add, Div, Sub};
struct F(f32);
struct Big(u64);
impl Sub for F { //~ ERROR not all trait items implemented, missing: `sub`
    type Output = f32;
}
impl Add for F { //~ ERROR not all trait items implemented, missing: `add`
    type Output = F;
}
impl PartialEq<u8> for Big { //~ ERROR not all trait items implemented, missing: `eq`
    type Output = Big; //~ ERROR type `Output` is not a member of trait `PartialEq`
}
impl Div<u64> for Big { //~ ERROR not all trait items implemented, missing: `div`
    type Output = Big;
}
impl Div<u64> for &Big { //~ ERROR not all trait items implemented, missing: `div`
    type Output = Big;
}
impl From<Big> for u64 {
    fn from(b: Big) -> u64 {
        b.0
    }
}
fn main() {}
