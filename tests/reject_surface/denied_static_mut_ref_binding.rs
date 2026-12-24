// flags: --edition 2024
static mut A: u8 = 1;
fn main() {
    let ref _a = unsafe { 1 };
    unsafe {
        let ref mut _b = A; //~ ERROR
    }
}
