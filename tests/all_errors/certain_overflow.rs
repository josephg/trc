// Operations of constants that fail for certain: also of 128 bits, and the negation of the smallest number.
const M: i32 = i32::MIN;
fn negated() {
    let a = -i32::MIN;
    let b = -M;
    let c = -(-128i8);
    let d = -i128::MIN;
    let e = -i64::MAX;
}
fn wide() {
    let a = u128::MAX + 1;
    let b = i128::MIN - 1;
    let c = 1u128 << 200;
    let d = 1u128 << 127;
    let e = 0u128 - 1;
    let f = 5u128 / 0;
}
fn places() {
    let mut x = 255u8;
    x += 1;
    let y = 1u8 >> (4 + 4);
    let z = 300i32 as u8 + 250;
}
fn main() {}
