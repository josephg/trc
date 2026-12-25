// Since 1.101 the intrinsics for numbers with a point are generic: each at run time and, where that goes, as a constant.
use std::hint::black_box as b;
macro_rules! all { ($t:ident $bits:ident) => { {
    const L: [$t; 9] = [2.5, -2.5, 0.49999997, -0.0, 1e30, 3.5, -7.25, $t::INFINITY, 1.0 / 3.0];
    const fn rounded(x: $t) -> [$bits; 5] { [x.floor().to_bits(), x.ceil().to_bits(), x.trunc().to_bits(), x.round().to_bits(), x.round_ties_even().to_bits()] }
    const C: [[$bits; 5]; 9] = { let mut r = [[0; 5]; 9]; let mut i = 0; while i < 9 { r[i] = rounded(L[i]); i += 1; } r };
    const M: $t = L[8].mul_add(3.0, -1.0);
    for i in 0..9 {
        let x = b(L[i]);
        assert_eq!(rounded(x), C[i]);
        println!("{x} {} {} {} {} {}", x.floor(), x.ceil(), x.trunc(), x.round(), x.round_ties_even());
        println!("{:e} {} {} {}", x.mul_add(b(L[(i + 1) % 9]), 0.1), x.abs().sqrt(), x.abs(), x.copysign(-1.0));
        println!("{} {} {}", x.powi(b(3)), x.powi(b(-2)), x.powi(b(0)));
    }
    assert_eq!(M, b(L[8]).mul_add(3.0, -1.0));
    println!("{M:e} {} {}", b(2.0 as $t).powf(0.5), b(-8.0 as $t).powf(3.0));
} } }
fn main() { all!(f32 u32); all!(f64 u64); }
