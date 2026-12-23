// flags: -C panic=unwind
// A drop on the way ends the program.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("not this one"); std::process::exit(7); } }
fn main() { let _b = D(66); panic!("first"); }
