#![allow(warnings)]
// Wrong code found on 23 December: box in a block, break out of a half-built value, constant conditions in closures, captures of arrays.
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } } fn mk(n: u8) -> D { println!("mk {n}"); D(n) }
mod m1 { use super::*; pub fn main() { let x = [1u64, 2, 3, 4]; let y = { let b = Box::new(x); { *b } }; println!("{y:?}"); let z = { let b = Box::new((7u64, 8u64, 9u64)); if y[0] == 1 { *b } else { (0, 0, 0) } }; println!("{z:?}"); } }
mod m2 { use super::*; fn f(b: Box<[u64; 5]>) -> [u64; 5] { let r = b; { let q = 1; { *r } } } pub fn main() { println!("{:?}", f(Box::new([5, 6, 7, 8, 9]))); } }
mod m3 { use super::*; pub fn main() { let t = 'b: { (mk(1), { break 'b (mk(2), mk(3)) }) }; println!("{} {}", t.0.0, t.1.0); } }
mod m4 { use super::*; pub fn main() { let mut n = 0; let t = loop { n += 1; let _k = (mk(n), if n == 2 { break (mk(8), mk(9)) } else { 0 }); }; println!("{} {}", t.0.0, t.1.0); } }
mod m5 { use super::*; pub fn main() { let x = std::hint::black_box(true); let c = || true || x; let d = || false && x; println!("{} {}", c(), d()); let e = |a: bool| true || a; println!("{}", e(x)); } }
mod m6 { use super::*; pub fn main() { let s = [1u64; 20]; let c = move || s.len(); println!("{} {}", size_of_val(&c), c()); let c = || s.len(); println!("{}", size_of_val(&c)); let r = &s; let c = move || r.len(); println!("{}", size_of_val(&c)); let c = || r.len(); println!("{}", size_of_val(&c)); } }
mod m7 { use super::*; pub fn main() { let s = [D(1), D(2)]; let c = move || s.len(); println!("{} {}", size_of_val(&c), c()); drop(c); println!("end"); } }
mod m8 { use super::*; pub fn main() { let s = [D(1), D(2)]; { let c = move || { let _ = s.len(); }; c(); println!("in"); } println!("end"); } }
mod m9 { use super::*; pub fn main() { let s = ([1u32; 5], 3); let c = move || s.0.len() + s.1; println!("{} {}", size_of_val(&c), c()); let c = move || s.0.is_empty(); println!("{} {}", size_of_val(&c), c()); let c = move || s.0.iter().len(); println!("{} {}", size_of_val(&c), c()); let c = move || size_of_val(&s); println!("{} {}", size_of_val(&c), c()); } }
fn main() { m1::main(); m2::main(); m3::main(); m4::main(); m5::main(); m6::main(); m7::main(); m8::main(); m9::main(); }
