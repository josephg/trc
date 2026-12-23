// flags: -C panic=unwind
// Nothing else prints.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } }
fn main() { let _b = D(66); panic!("first"); }
