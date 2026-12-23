// `*a == *b` where the type has no size in some instances: the operands are the places themselves, with their lengths.
use std::rc::Rc; use std::sync::Arc;
trait X { fn n(&self) -> i32; } impl X for i32 { fn n(&self) -> i32 { *self } } impl PartialEq for dyn X { fn eq(&self, o: &dyn X) -> bool { println!("eq dyn {}", self.n() + o.n()); self.n() == o.n() } }
fn eq<T: ?Sized + PartialEq>(a: &T, b: &T) -> [bool; 4] { let c = &b; [*a == *b, *a != *b, *a == **c, a == b] }
fn two<T: ?Sized + PartialEq<U>, U: ?Sized>(a: &T, b: &U) -> bool { *a == *b }
fn lt<T: ?Sized + PartialOrd>(a: &T, b: &T) -> [bool; 4] { [*a < *b, *a <= *b, *a > *b, *a >= *b] }
fn late<'a, T: ?Sized + PartialEq>(a: &'a T, f: impl Fn(bool) -> &'a T, x: bool) -> bool { *a == *if x { f(true) } else { f(false) } }
struct W<T: ?Sized>(Box<T>); impl<T: ?Sized + PartialEq> PartialEq for W<T> { fn eq(&self, o: &W<T>) -> bool { *self.0 == *o.0 } fn ne(&self, o: &W<T>) -> bool { *self.0 != *o.0 } }
fn main() {
    println!("{:?} {:?} {:?} {:?}", eq(&1, &1), eq("ab", "ab"), eq(&[1, 2][..], &[1, 3][..]), eq::<[u8]>(&[], &[])); println!("{:?}", eq::<dyn X>(&3, &3));
    println!("{} {} {}", two("a", "a"), two(&[1u8, 2][..], &[1u8, 2]), two(&[1u8, 2], &[1u8, 3][..])); println!("{:?} {:?}", lt("a", "b"), lt(&[2, 1][..], &[2][..]));
    println!("{} {}", late("ab", |x| if x { "ab" } else { "" }, true), late("ab", |x| if x { "ab" } else { "" }, false));
    println!("{} {}", W::<str>("a".into()) == W("a".into()), W::<[i32]>(Box::new([1])) != W(Box::new([1])));
    let a: Rc<[u32]> = Rc::new([3, 2, 1]); let c: Rc<[u32]> = Rc::from(&[3u32, 2, 1][..]); println!("{} {} {} {:?}", a == c, a != c, a.eq(&c), a.cmp(&c)); let s: Rc<str> = "ab".into(); println!("{} {}", s == Rc::from("ab"), s == Rc::from("ac"));
    let x: Box<[u32]> = Box::new([1, 2]); println!("{} {}", x == Box::from([1, 2]), x == Box::from([2, 2])); let y: Arc<[f32]> = Arc::from([1.0]); println!("{} {}", y == y, y == Arc::from([1.0]));
    #[derive(PartialEq, PartialOrd, Debug)] struct U<T: ?Sized>(u8, T); let p: &U<[u32]> = &U(1, [1, 2]); let q: &U<[u32]> = &U(1, [1, 3]); println!("{} {} {:?}", p == q, *p == *p, p.partial_cmp(q));
}
