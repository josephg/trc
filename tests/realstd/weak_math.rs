// Mathematics out of compiler_builtins where rustc has it from there, and a fn of the program with the name of one of these.
use std::hint::black_box;
#[unsafe(no_mangle)]
extern "C" fn fdim(a: f64, b: f64) -> f64 {
    a * 100.0 + b
}
mod c {
    unsafe extern "C" {
        pub fn fdim(a: f64, b: f64) -> f64;
        pub fn fmaximum(a: f64, b: f64) -> f64;
        pub fn roundeven(a: f64) -> f64;
    }
}
fn main() {
    for x in [3.0f64, 0.1, 27.0, 1e300, 5.5, 7.7, 1e-310, -11.3, 0.0, -0.0, f64::INFINITY, f64::NAN] {
        println!("{:x} {:x}", black_box(x).cbrt().to_bits(), black_box(x as f32).cbrt().to_bits());
        println!("{:?} {:?} {:?}", black_box(x) % 0.7, black_box(x).mul_add(3.0, 1.0), black_box(x).round_ties_even());
    }
    let mut h = 0u64;
    let mut x = 1.0f64;
    for _ in 0..20000 {
        x = x * 1.0371 + 0.01;
        if x > 1e200 { x = 1e-200; }
        h = h.rotate_left(5) ^ x.cbrt().to_bits();
    }
    println!("{h:x}");
    println!("{} {}", 7u128.pow(40) / black_box(3), black_box(3.7e30f64) as i128);
    unsafe { println!("{} {:?} {}", c::fdim(black_box(5.0), 3.0), c::fmaximum(1.0, f64::NAN), c::roundeven(black_box(2.5))); }
}
