// Constants with values that need drop, but not there: nothing of them is left.
struct D(u8);
impl Drop for D { fn drop(&mut self) {} }
const E: u8 = { let v = D(3); std::mem::forget(v); 1 };
const G: Option<D> = { let v: Option<D> = None; v };
const H: u8 = { let v: Option<D> = None; 1 };
const K: usize = { let v: [D; 0] = []; v.len() };
const N: (D, u8) = { let v = D(1); let w = v; (w, 1) };
const O: &(D, u8) = &(D(1), 2);
const P: u8 = { let v = std::mem::ManuallyDrop::new(D(1)); 1 };
const Q: Option<Vec<u8>> = { let v = None; if true { v } else { None } };
fn main() { println!("{}", E as usize + H as usize + K + N.1 as usize + O.1 as usize); }
