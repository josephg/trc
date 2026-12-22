struct D(u8);
impl Drop for D { fn drop(&mut self) {} }
fn main() { let x = [D(1), D(2)]; let [r @ .., _] = x; let y = x; }
