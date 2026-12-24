#![deny(improper_ctypes_definitions)]
extern "C" fn take(s: &str) -> usize { s.len() }
fn main() {
    if std::hint::black_box(false) { println!("{}", take("x")); }
}
