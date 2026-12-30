// edition: 2024
// A constant with a destructor: dropped where it is used, never in the constant.
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
const fn new(x: u8) -> D { D(x) }
const fn pass(d: D) -> D { let e = d; e }
const fn opt() -> usize { let v: Option<D> = None; let w: Vec<D> = Vec::new(); std::mem::forget(w); match &v { None => 4, Some(_) => 5 } }
const A: D = pass(new(4));
static S: D = new(5);
fn main() { let a = A; println!("{} {} {}", a.0, S.0, opt()); }
