// Pointers to types with parameters: their size is known unless what they point to may have no size.
use std::mem::transmute;
#[repr(transparent)] struct W<T: ?Sized>(T);
trait A { type B; type C: ?Sized; } impl A for u8 { type B = u16; type C = str; }
fn wrap<T: ?Sized>(t: &T) -> &W<T> { unsafe { transmute(t) } }
fn thin<T>(t: &T) -> usize { unsafe { transmute(t) } }
fn addr<T: Copy>(t: *const W<T>) -> *const u8 { unsafe { transmute(t) } }
fn slice<T>(t: &[T]) -> &[W<T>] { unsafe { transmute(t) } }
fn pair<T>(t: &[T]) -> (usize, usize) { unsafe { transmute(t) } }
fn assoc<T: A>(t: &T::B) -> usize { unsafe { transmute(t) } }
fn open<T: A>(t: &T::C) -> &W<T::C> { unsafe { transmute(t) } }
fn bx<T>(t: Box<T>) -> &'static mut T { unsafe { transmute(t) } }
fn main() {
    let s = String::from("text");
    println!("{} {}", &wrap::<str>(&s).0, wrap(&5).0);
    let x = 7u16;
    println!("{} {}", thin(&x) == &x as *const u16 as usize, addr(&W(3u8)).is_null());
    println!("{} {}", slice(&[1, 2, 3])[1].0, pair(&[1u64, 2]).1);
    println!("{} {}", assoc::<u8>(&x) == thin(&x), &open::<u8>("abc").0);
    println!("{}", bx(Box::new(8)));
}
