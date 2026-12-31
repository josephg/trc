// What a fn makes of a closure and gives as `impl Drop` is dropped like anything else.
struct D<F: FnOnce()>(Option<F>); impl<F: FnOnce()> Drop for D<F> { fn drop(&mut self) { (self.0.take().unwrap())() } }
fn dr<F: FnOnce()>(f: F) -> impl Drop { D(Some(f)) } fn pl<F: FnOnce()>(f: F) -> impl Sized { D(Some(f)) } fn di<F: FnOnce()>(f: F) -> D<F> { D(Some(f)) }
macro_rules! m { ($e:expr) => { let _g = dr(|| println!($e)); } }
fn main() {
  { let _g = dr(|| println!("1 impl Drop")); println!("in 1"); } { let _g = pl(|| println!("2 impl Sized")); println!("in 2"); } { let _g = di(|| println!("3 D")); println!("in 3"); }
  { let _g = dr(move || println!("4 move")); println!("in 4"); } { m!("5 macro"); println!("in 5"); } { m!("6a"); m!("6b"); println!("in 6"); }
  { let n = 7; let _g = dr(|| println!("{n} borrow")); println!("in 7"); } fn g() { let _g = dr(|| println!("8 fn")); println!("in 8"); } g();
  let _g = dr(|| println!("9 end")); drop(dr(|| println!("10 drop"))); dr(|| println!("11 temp"));
}
