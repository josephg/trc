fn main() {
    let ref _a: &[u8] = &[1u8, 2]; //~ ERROR E0308
    let ref _b: u8 = 3u16; //~ ERROR E0308
    let ref _c: u64 = 3;
}
