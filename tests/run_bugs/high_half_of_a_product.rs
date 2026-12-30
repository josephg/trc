#[inline(never)] fn h(a: u64, b: u64) -> u64 { ((a as u128 * b as u128) >> 64) as u64 }
#[inline(never)] fn l(a: u64, b: u64) -> u64 { let p = a as u128 * b as u128; (p as u64 >> 63) + (p >> 64) as u64 }
#[inline(never)] fn c(a: u64, b: u64) -> (u64, u64) { let p = a as u128 * b as u128; (p as u64, (p >> 64) as u64) }
#[inline(never)] fn m(a: (u64, i16), b: (u64, i16)) -> (u64, i16) { let p = a.0 as u128 * b.0 as u128; let (l, h) = (p as u64, (p >> 64) as u64); (h + (l >> 63), a.1 + b.1) }
fn main() {
    let (a, b) = (std::hint::black_box(13835058055282165760u64), std::hint::black_box(11258999068426240000u64));
    println!("{} {} {:?} {:?}", h(a, b), l(a, b), c(a, b), m((a, 1), (b, 2)));
    println!("{} {}", h(u64::MAX, a | 1), h(b, 3));
    println!("{:?} {:e} {:.3} {}", std::hint::black_box(1.5f64), a as f64, 1.0 / a as f64, b as f32);
}
