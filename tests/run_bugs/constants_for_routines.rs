// Constants as arguments of routines of the runtime: on wasm each needs its type.
use std::hint::black_box as b;
fn main() {
    let (x, y) = (b(7.5f64), b(-5.5f32));
    println!("{} {} {} {}", x % 2.0, 2.0 % x, y % 2.0, 9.0 % y);
    println!("{} {} {} {}", 2.5f64.floor(), (-2.5f64).ceil(), 2.5f64.round_ties_even(), 2.5f32.round());
    println!("{} {} {}", x.floor(), y.trunc(), x.round());
    println!("{} {}", 1e20f64 as u128, -1e20f64 as i128);
    let (w, n) = (b(1u128), b(100u32));
    println!("{} {} {}", w << n, (w << 90) >> b(80), b(-1i128 << 90) >> b(80));
    println!("{} {}", w << 100, b(u128::MAX) >> 65);
}
