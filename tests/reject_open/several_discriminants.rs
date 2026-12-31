enum E {
    A = 1i64, //~ ERROR E0308
    B = 2u8, //~ ERROR E0308
    C,
}
fn main() { let _ = E::C as u8; }
