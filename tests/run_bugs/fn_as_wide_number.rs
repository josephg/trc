// The address of a fn that is only named, as a number of 128 bits.
fn one() -> u8 {
    1
}
fn main() {
    let (a, b) = (one as u128, one as i128);
    println!("{} {}", a == one as usize as u128, b == one as fn() -> u8 as i128);
    println!("{}", a >> 64);
}
