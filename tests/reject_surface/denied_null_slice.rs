fn main() {
    let _a: &[u8] = unsafe { std::slice::from_raw_parts(0 as *const u8, 0) }; //~ ERROR
}
