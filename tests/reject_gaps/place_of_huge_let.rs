fn main() {
    let small = [0u8; 3];
    let _big: [u8; 1 << 62] = //~ ERROR
        [0; 1 << 62];
    let _ = small;
}
