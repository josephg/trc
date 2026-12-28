// An enum without data whose discriminant has 128 bits goes through C calls as that integer: on wasm as two numbers,
// not as an address.
#[repr(u128)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wide {
    Low = 1 << 100,
    High = u128::MAX,
}
#[inline(never)]
extern "C" fn low(a: u8, x: Wide, b: u8) -> u64 {
    a as u64 + b as u64 + (x == Wide::Low) as u64
}
#[inline(never)]
extern "C" fn other(x: Wide) -> Wide {
    if x == Wide::Low { Wide::High } else { Wide::Low }
}
fn main() {
    let of_integer: extern "C" fn(u8, u128, u8) -> u64 = unsafe { std::mem::transmute(low as extern "C" fn(u8, Wide, u8) -> u64) };
    println!("{} {}", of_integer(10, 1 << 100, 20), of_integer(10, u128::MAX, 20));
    println!("{} {:?} {:?}", low(1, Wide::Low, 2), other(Wide::Low), other(Wide::High));
}
