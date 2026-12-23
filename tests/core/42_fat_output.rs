// A generic fn returns `&I::Output`, which is one word or two; calls in between overwrite all registers that a result could be left in.
use std::slice::SliceIndex;
extern "C" { fn putchar(c: i32) -> i32; }
#[inline(never)] fn noise(a: usize, b: usize, c: usize, d: usize, n: usize) -> (usize, usize) { if n == 0 { (a ^ b, c ^ d) } else { let (x, y) = noise(b + 1, c + 3, d + 7, a + 11, n - 1); (x.wrapping_mul(31) + n, y ^ x) } }
trait Ix<T: ?Sized> { type Out: ?Sized; unsafe fn at(self, s: *const T) -> *const Self::Out; }
struct Tail(usize); impl Ix<[u16]> for Tail { type Out = [u16]; unsafe fn at(self, s: *const [u16]) -> *const [u16] { unsafe { &(&*s)[self.0..] } } }
struct One(usize); impl Ix<[u16]> for One { type Out = u16; unsafe fn at(self, s: *const [u16]) -> *const u16 { unsafe { &(&*s)[self.0] } } }
struct Sub(usize, usize); impl Ix<str> for Sub { type Out = str; unsafe fn at(self, s: *const str) -> *const str { unsafe { &(&*s)[self.0..self.1] } } }
fn now<T: ?Sized, I: Ix<T>>(s: &T, i: I) -> &I::Out { unsafe { &*i.at(s) } }
fn later<T: ?Sized, I: Ix<T>>(s: &T, i: I) -> &I::Out { let r = unsafe { &*i.at(s) }; let n = noise(1, 2, 3, 4, 5); if n.0 == 0 { loop {} } r }
struct Bye<'a>(&'a mut usize); impl Drop for Bye<'_> { fn drop(&mut self) { let n = noise(5, 6, 7, 8, 9); *self.0 += n.0 ^ n.1; } }
fn dropped<'a, T: ?Sized, I: Ix<T>>(s: &'a T, i: I, m: &mut usize) -> &'a I::Out { let _b = Bye(m); unsafe { &*i.at(s) } }
fn two<'a, T: ?Sized, I: Ix<T>, J: Ix<T>>(s: &'a T, i: I, j: J) -> (&'a I::Out, u8, &'a J::Out) { let a = later(s, i); let b = later(s, j); noise(1, 1, 1, 1, 3); (a, 7, b) }
fn maybe<'a, T, I: SliceIndex<[T]>>(s: &'a [T], i: I) -> Option<&'a I::Output> { let r = s.get(i); let n = noise(9, 8, 7, 6, 4); if n.0 == 0 { None } else { r } }
fn index<'a, T, I: SliceIndex<[T]>>(s: &'a [T], i: I) -> &'a I::Output { let r = &s[i]; noise(3, 1, 4, 1, 5); r }
fn change<'a, T, I: SliceIndex<[T]>>(s: &'a mut [T], i: I) -> &'a mut I::Output { let r = unsafe { s.get_unchecked_mut(i) }; noise(2, 7, 1, 8, 2); r }
fn put(s: &str) { for b in s.bytes() { unsafe { putchar(b as i32); } } unsafe { putchar(10); } }
fn main() {
    let mut v = [10u16, 20, 30, 40, 50]; let mut m = 0;
    assert!(now(&v[..], Tail(2)) == [30, 40, 50] && later(&v[..], Tail(1)).len() == 4 && dropped(&v[..], Tail(3), &mut m) == [40, 50]);
    assert!(*now(&v[..], One(2)) == 30 && *later(&v[..], One(1)) == 20 && *dropped(&v[..], One(3), &mut m) == 40 && m != 0);
    put(now("generic", Sub(1, 4))); put(later("generic", Sub(3, 7))); put(dropped("generic", Sub(0, 3), &mut m));
    let (a, b, c) = two(&v[..], Tail(3), One(0)); assert!(a.len() == 2 && a[1] == 50 && b == 7 && *c == 10);
    let (a, b, c) = two("two words", Sub(0, 3), Sub(4, 9)); put(a); put(c); assert!(b == 7);
    assert!(maybe(&v, 1..4).unwrap() == [20, 30, 40] && maybe(&v, 3) == Some(&40) && maybe(&v, 3..9).is_none() && maybe(&v, 9).is_none());
    assert!(index(&v, ..2) == [10, 20] && *index(&v, 4) == 50 && index(&v, ..).len() == 5);
    change(&mut v, 1..3)[1] = 31; *change(&mut v, 0) = 11; assert!(v == [11, 20, 31, 40, 50]);
    let s = "Grüße"; put(unsafe { s.get_unchecked(2..6) }); put(s.get(4..).unwrap()); assert!(s.get(3..).is_none());
}
