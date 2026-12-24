// flags: --edition 2024
static mut A: (u8, u8) = (1, 2);
fn main() {
    let _a = unsafe { &A.1 }; //~ ERROR
}
