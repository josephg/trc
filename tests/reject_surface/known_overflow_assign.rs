fn main() {
    let mut x: u8 = 255;
    x += 1; //~ ERROR
    let _ = x;
}
