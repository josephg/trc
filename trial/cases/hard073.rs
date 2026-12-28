use lab::*; fn main() { let mut g = None; for n in 0..3 { if let Some(h) = &g { let _ = call(h); } g = Some(move || n) } }
fn call(h: &impl Fn() -> i32) -> i32 { let r = h(); show!(r); r }
