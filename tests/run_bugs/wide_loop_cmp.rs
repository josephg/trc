// The variable of a loop over a 128-bit range on the right of a comparison.
fn half(a: u128) -> u128 { a / 2 }
fn main() {
    let a = 5u128; let mut n = 0;
    for i in a..=9 { if a <= i { n += 1; } if half(12) == i { n += 10; } if a.pow(2) > i { n += 100; } }
    for i in -2..2i128 { if half(2) as i128 > i { n += 1000; } }
    for i in (u128::MAX - 1)..=u128::MAX { assert!(a < i); n += 10000; }
    assert_eq!(n, 23515);
}
