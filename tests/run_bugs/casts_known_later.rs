// `as _`, `as *mut _` and `as Box<_>` where only later code tells what is meant.
use std::{error::Error, fmt::{Debug, Display}, mem::MaybeUninit};
fn new<T: ?Sized, U, F: FnOnce(*mut U) -> *mut T>(u: U, cast: F) -> *mut T { cast(Box::into_raw(Box::new(u))) }
fn a<R: Debug + 'static>(r: R) -> *mut dyn Debug { new(r, |p| p as *mut _) }
struct F(Box<dyn Error + Send + Sync>);
impl F { fn e(&self) -> &(dyn Error + Send + Sync + 'static) { &*self.0 } }
fn all(l: &[F]) -> impl Iterator<Item = &(dyn Error + 'static)> + '_ { l.iter().map(|f| f.e() as _) }
fn pick<'a>(x: Option<&'a dyn Display>, y: &'a u8) -> Option<&'a dyn Display> { match (x, *y) { (Some(v), _) => Some(&*v), (None, 1..) => Some(y as _), _ => None } }
fn raw(b: &mut [u8]) -> &mut [MaybeUninit<u8>] { unsafe { &mut *(b as *mut [u8] as *mut _) } }
fn twice(x: &str) -> Option<usize> { Some(x.len() * 2) }
struct B { l: Vec<Box<dyn Fn(&str) -> Option<usize> + Send>> }
fn b() -> B { let l = vec![Box::new(twice) as Box<_>]; B { l } }
fn main() {
    unsafe { println!("{:?} {:?}", &*a(5u8), &*a("x")); }
    for e in all(&[F("one".into()), F("two".into())]) { println!("{e}"); }
    println!("{} {}", pick(None, &3).unwrap(), pick(Some(&"s"), &3).unwrap());
    let mut m = [1, 2, 3]; raw(&mut m)[1].write(9); println!("{m:?}");
    println!("{:?}", b().l[0]("abc"));
}
