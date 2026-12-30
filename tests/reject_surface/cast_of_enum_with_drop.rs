enum E { A = 0, B = 1 }
impl Drop for E { fn drop(&mut self) {} }
fn main() { let e = E::A; let _ = e as u32; let _ = E::B; } //~ ERROR
