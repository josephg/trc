use std::fmt::Debug;
struct B<X: ?Sized>(u8, X); struct N<X: ?Sized> { a: u16, b: B<X> }
#[repr(align(32))] #[derive(Debug)] struct Big(u8);
fn main() {
  let r: &B<[u8]> = &B(1, [2u8, 3]); println!("{} {:?}", r.1.len(), &r.1);
  let x: Box<N<[u32]>> = Box::new(N { a: 1, b: B(2, [3, 4, 5]) }); println!("{} {} {:?}", x.a, x.b.0, &x.b.1);
  let d: &B<dyn Debug> = &B(7, 9u64); println!("{} {:?}", d.0, &d.1);
  let e: &N<dyn Debug> = &N { a: 3, b: B(4, Big(5)) }; println!("{} {}", e.a, e.b.0);
  let d: &B<dyn Debug> = &B(7, Big(6)); println!("{} {:?}", d.0, &d.1);
  let f = || d.1.type_name(); println!("{}", f());
}
trait T: Debug { fn type_name(&self) -> usize; } impl<X: Debug + ?Sized> Tn for X {} trait Tn: Debug { fn type_name(&self) -> usize { std::mem::size_of_val(self) } }
