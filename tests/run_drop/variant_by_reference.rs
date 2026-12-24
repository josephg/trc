// A value whose variant a match has just told may be another one after something was stored through a reference to it.
extern "C" { fn putchar(c: i32) -> i32; }
struct D(u8);
impl Drop for D { fn drop(&mut self) { unsafe { putchar(self.0 as i32); } } }
enum E { A(D), B(i32) }
impl E { fn set(&mut self) { *self = E::A(D(b's')); } }
struct S { e: E, d: D }
fn put(e: &mut E) { *e = E::A(D(b'p')); }

fn closure() { let mut v = E::B(1); match v { E::A(_x) => {} E::B(_) => { let mut f = || { v = E::A(D(b'c')); }; f(); } } v = E::A(D(b'.')); }
fn argument() { let mut v = E::B(1); if let E::A(_x) = v {} else { put(&mut v) } v = E::A(D(b'.')); }
fn method() { let mut v = E::B(1); match v { E::A(_x) => {} _ => v.set() } v = E::A(D(b'.')); }
fn raw() { let mut v = E::B(1); match v { E::A(_x) => {} _ => { let p = &raw mut v; unsafe { *p = E::A(D(b'r')); } } } v = E::A(D(b'.')); }
fn pattern() { let mut v = E::B(1); match v { E::A(_x) => {} _ => { let ref mut f = v; put(f); } } v = E::A(D(b'.')); }
fn around() { let mut s = S { e: E::B(1), d: D(b'd') }; match s.e { E::A(_x) => {} _ => { let t = &mut s; put(&mut t.e); } } s.e = E::B(2); }
fn boxed() { let mut v = Box::new(E::B(1)); match *v { E::A(_x) => {} _ => put(&mut *v) } *v = E::A(D(b'.')); }
fn never(n: i32) { let mut v = if n == 0 { E::A(D(b'a')) } else { E::B(n) }; match v { E::A(_x) => {} E::B(ref mut m) => *m = 3 } v = E::A(D(b'.')); }

fn main() {
    for f in [closure, argument, method, raw, pattern, around, boxed] { f(); unsafe { putchar(10); } }
    never(0);
    never(1);
    unsafe { putchar(10); }
}
