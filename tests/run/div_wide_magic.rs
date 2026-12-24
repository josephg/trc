// Division of 64-bit numbers by constants: the factor may need all of its 64 bits, which as a signed number is less by 2^64.
use std::hint::black_box;

const NUMBERS: [i64; 12] = [0, 1, -1, 99, -99, 100, -101, 123_456_789_012_345, -123_456_789_012_345, i64::MAX, i64::MIN, i64::MIN + 1];

macro_rules! by {
    ($($d:literal)*) => { $({
        let mut sum = 0i64;
        for n in NUMBERS {
            let n = black_box(n);
            let (q, r) = (n / $d, n % $d);
            assert_eq!(q.wrapping_mul($d).wrapping_add(r), n);
            assert_eq!((q, r), (n / black_box($d), n % black_box($d)));
            assert_eq!(n as u64 / $d, n as u64 / black_box($d));
            sum = sum.wrapping_mul(31).wrapping_add(q ^ r);
        }
        println!("{} {sum}", $d as i64);
    })* };
}

fn main() {
    by!(3 5 6 7 9 10 11 12 13 25 60 100 125 625 641 1000 1024 3600 86400 1_000_000 1_000_000_007 6_700_417 9_223_372_036_854_775_807);
}
