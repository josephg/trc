// A method of the value of what never returns.
fn main() { let c = std::hint::black_box(false); if c { let x = panic!(); #[allow(unreachable_code)] x.clone(); } println!("ok"); }
