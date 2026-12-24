fn main() {
    let x = 0;
    let _ = &x as *const u8; //~ ERROR
}
