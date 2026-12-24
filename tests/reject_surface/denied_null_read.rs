fn main() {
    let _a: u8 = unsafe { std::ptr::read(std::ptr::null()) }; //~ ERROR
}
