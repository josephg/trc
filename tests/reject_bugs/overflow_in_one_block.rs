// A variable that is written twice is known up to the end of the block.
fn main() {
    let mut a = 255u8;
    a += 1; //~ ERROR this arithmetic operation will overflow
    let b = 255u8;
    std::process::id();
    let c = b + 1; //~ ERROR this arithmetic operation will overflow
    let last = a;
    println!("{} {}", last, c);
}
