// flags: -C panic=unwind
// The import is only called by a `drop` that only a panic gets to.
extern "C" { fn puts(p: *const u8) -> i32; }
struct D(u8);
impl Drop for D { fn drop(&mut self) { unsafe { puts([self.0, 0].as_ptr()); } } }
fn main() { let _b = D(66); panic!("first"); }
