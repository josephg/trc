#[repr(u8)]
enum E {
    A = 255,
    B, //~ ERROR
}
fn main() { let _ = E::A; }
