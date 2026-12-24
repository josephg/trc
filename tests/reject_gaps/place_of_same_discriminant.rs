#[repr(u8)]
#[derive(Clone, Copy)]
enum E { //~ ERROR
    A = 1,
    B = 1,
}
fn main() { let _ = E::A; }
