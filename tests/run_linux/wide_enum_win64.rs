// An enum without data whose discriminant has 128 bits is that integer: with the convention of Windows it comes back in
// a register for vectors, not at an address that the caller gives.
#[repr(i128)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wide {
    Low = i128::MIN,
    High = 5,
}
#[inline(never)]
extern "win64" fn wide(high: bool) -> Wide {
    if high { Wide::High } else { Wide::Low }
}
fn main() {
    let as_integer: extern "win64" fn(bool) -> i128 = unsafe { std::mem::transmute(wide as extern "win64" fn(bool) -> Wide) };
    println!("{:x} {:x}", as_integer(true), as_integer(false));
    println!("{:?} {:?}", wide(true), wide(false));
}
