// `T: Unsize<U>`, where only the caller knows both: thin boxes, and by hand.
#![feature(thin_box, unsize)]
use std::boxed::ThinBox; use std::marker::Unsize; use std::fmt::Display;
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } }
impl Display for D { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self.0) } }
struct Z; impl Drop for Z { fn drop(&mut self) { println!("drop z") } } impl Display for Z { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("zzz") } }
fn open<U: ?Sized, T: Unsize<U>>(t: Box<T>) -> Box<U> { t }
fn by_ref<U: ?Sized, T: Unsize<U>>(t: &T) -> &U { t }
struct W<T: ?Sized>(u8, T);
fn main() {
  let a = ThinBox::<[i32]>::new_unsize([1, 2, 3, 4]); println!("{:?} {}", a, size_of_val(&a));
  let e = ThinBox::<[i32]>::new_unsize([0i32; 0]); println!("{:?}", e);
  let d: ThinBox<dyn Display> = ThinBox::new_unsize(D("a thin one")); println!("{d}"); drop(d);
  let z: ThinBox<dyn Display> = ThinBox::new_unsize(Z); println!("{z}"); drop(z);
  let b = open::<dyn Display, D>(Box::new(D("boxed"))); println!("{b}");
  let s = open::<[D], [D; 2]>(Box::new([D("x"), D("y")])); println!("{}", s.len());
  println!("{}", by_ref::<[u8], _>(&[1u8, 2, 3]).len()); println!("{}", by_ref::<W<[u16]>, _>(&W(1, [1u16, 2])).1.len());
  println!("{}", by_ref::<W<dyn Display>, _>(&W(1, 77)).1.to_string());
  println!("{}", ThinBox::new(9u64));
}
