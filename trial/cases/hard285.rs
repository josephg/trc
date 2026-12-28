use lab::*; fn main() { let mut g = None; for n in 0..3 { let k = n * 2; if let Some(h) = g { let h = h; show!(call(&h)); } g = Some(move || k + n) } }
fn call(f: &impl Fn() -> i32) -> i32 { f() }
