// Merging arms, and types under many pointers that are found out late.
use std::ops::{Deref, Range};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
struct B<T>(T);
impl<T> Deref for B<T> { type Target = T; fn deref(&self) -> &T { p(b'b'); &self.0 } }
fn s(x: &str) { for c in x.as_bytes().iter() { p(*c); } p(10); }
fn deep<T>(x: &&&&T) -> T where T: Copy { ****x }
fn put<T: Copy>(o: &mut Option<&&&T>, v: &'static &'static &'static T) { *o = Some(v); }
struct Rd<'a, T> { r: &'a &'a &'a &'a T }
impl<'a, T: Copy> Rd<'a, T> { fn get(&self) -> T { ****self.r } fn r3(&self) -> &'a &'a &'a T { *self.r } }
fn pick<'a>(n: u8, a: &'a B<&'static str>, b: &'a &'a str, m: &'a mut &'static str) -> &'a str {
    let x = match n { 0 => "zero", 1 => *b, 2 => b, 3 => a, _ => m }; x
}
fn main() {
    s(pick(0, &B("a"), &"b", &mut "m")); s(pick(1, &B("a"), &"b", &mut "m")); s(pick(2, &B("a"), &"b", &mut "m")); s(pick(3, &B("a"), &"b", &mut "m")); s(pick(9, &B("a"), &"b", &mut "m"));
    let mut k = 1u8; let mut l = 2u8;
    let r = if k == 1 { &k } else { &mut l }; p(b'0' + *r); p(10);
    let r = if k == 1 { &mut l } else { &k }; p(b'0' + *r); p(10);
    let v = [&&k, &&5]; p(b'0' + **v[1]); let v = ["a", &B("bb"), &&"c"]; s(v[1]); s(v[2]);
    let x = deep(&&&&7); p(b'0' + x); let y = 3u8; p(b'0' + deep(&&&&y)); p(10);
    let mut o = None; put(&mut o, &&&4u8); p(b'0' + ***o.unwrap()); p(10);
    let q = Rd { r: &&&&6 }; p(b'0' + q.get()); p(b'0' + ***q.r3()); let z: u8 = q.get(); p(b'0' + z); p(10);
    let mut w = None; { let a = &&&w; if a.is_none() { p(b'n'); } } w = Some(1u8); p(b'0' + w.unwrap()); p(10);
    let c = |x: &&&&u8| ****x + b'0'; p(c(&&&&8)); let f = |x| { let y = &&&&x; let z: &&&&u8 = y; ****z }; p(f(b'f')); p(10);
    let a = [1u8, 2, 3, 4, 5]; let r = 1..3; let r2: Range<usize> = r.clone(); p(b'0' + a[r][0]); p(b'0' + a[r2.clone()].len() as u8); p(b'0' + a[..][r2][1]); let i = 2..=3; p(b'0' + a[i][1]); let f = 3..; p(b'0' + a[f][0]); p(10);
}
