// flags: --edition 2024
static mut A: Vec<u8> = Vec::new();
fn main() {
    unsafe { A.push(1); } //~ ERROR
}
