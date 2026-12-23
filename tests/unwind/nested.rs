// flags: -C panic=unwind
// A panic while one is being written.
struct D; impl std::fmt::Display for D { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { panic!("in fmt") } }
fn main() { println!("a"); let _ = std::panic::catch_unwind(|| panic!("{}", D)); println!("not here"); }
