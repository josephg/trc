// Fns with C's calling convention defined and called in the program: every way to name, pass and call them.
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: i64) { if n < 0 { unsafe { putchar(45); } return num(-n); } if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn say(n: i64) { num(n); unsafe { putchar(32); } }

#[repr(C)] #[derive(Clone, Copy)] struct P { x: i32, y: i64 }
#[repr(C)] #[derive(Clone, Copy)] struct Big { a: [i64; 5], b: u8 }
#[repr(C)] #[derive(Clone, Copy)] struct One { v: i16 }
#[repr(C)] #[derive(Clone, Copy)] struct Tri { a: [u8; 3] }
#[repr(C)] #[derive(Clone, Copy)] struct Nest { a: Tri, b: One, c: u16 }
#[derive(Clone, Copy)] enum Color { Red, Green = 5, Blue }
#[derive(Clone, Copy)] struct Empty;

extern "C" fn plain(a: i8, b: u8, c: i16, d: u16, e: bool, f: char, g: i64, h: usize, i: i8, j: u8) -> i8 { say(a as i64); say(b as i64); say(c as i64); say(d as i64); say(e as i64); say(f as i64); say(g); say(h as i64); say(i as i64); say(j as i64); a }
pub extern "C" fn small(mut t: Tri, o: One) -> Nest { t.a[1] += 1; Nest { a: t, b: One { v: o.v - 1 }, c: 9 } }
extern "C" fn big(mut b: Big, p: P) -> Big { b.a[4] += p.y; b.b = p.x as u8; b }
unsafe extern "C" fn unit(_: (), e: Empty, n: i32) { let _x = e; say(n as i64); }
extern fn color(c: Color) -> Color { match c { Color::Red => Color::Green, Color::Green => Color::Blue, Color::Blue => Color::Red } }
extern "C" fn over(a: P, b: P, c: P, d: P, e: P, f: i32) -> P { P { x: a.x + b.x + c.x + d.x + e.x + f, y: a.y - e.y } }
extern "C" fn rec(n: i32, b: Big) -> i64 { if n == 0 { b.a[0] } else { rec(n - 1, Big { a: [b.a[0] + n as i64; 5], b: 0 }) + b.a[1] } }
extern "C" fn id<T>(x: T, n: i32) -> T { say(n as i64); x }
extern "C" fn deref<T: Copy>(p: *const T) -> T { unsafe { *p } }
extern "C" fn big_frame(n: usize, p: P) -> P { let mut a = [0i64; 9000]; a[n] = p.y; a[n + 1] = 3; P { x: a[n + 1] as i32 + p.x, y: a[n] } }

struct D(i32);
impl Drop for D { fn drop(&mut self) { say(self.0 as i64); } }
extern "C" fn owns(a: D, b: D) -> D { say(1); let _c = b; a }
extern "C" fn early(a: D, n: i32) -> D { if n > 3 { return D(n); } if n < 0 { panic_(); } a }
fn panic_() { let a = [1]; let mut i = 0; while i < 5 { say(a[i]); i += 1; } }
extern "C" fn clo(n: i32) -> P { let f = |k: i64| -> P { P { x: n, y: k } }; let g = |k| if k > 1 { return f(k); } else { f(-k) }; g(n as i64) }

type Cb = extern "C" fn(P, i32) -> P;
struct Ops { f: Cb, g: Option_, h: unsafe extern "C" fn(i32) -> i32 }
enum Option_ { None, Some(extern "C" fn(Big, P) -> Big) }
extern "C" fn addp(p: P, n: i32) -> P { P { x: p.x + n, y: p.y - n as i64 } }
extern "C" fn mulp(p: P, n: i32) -> P { P { x: p.x * n, y: p.y * n as i64 } }
static TABLE: [Cb; 2] = [addp, mulp];
static PUT: unsafe extern "C" fn(i32) -> i32 = putchar;
fn with<T>(f: extern "C" fn(T, i32) -> T, x: T) -> T { f(x, 8) }
fn pick(n: i32) -> Cb { if n == 0 { addp } else { mulp } }
fn twice(f: Cb, p: P) -> P { f(f(p, 2), 3) }
impl P { fn show(self) { say(self.x as i64); say(self.y); } }

fn main() {
    say(plain(-1, 255, -300, 65535, true, 'z', -5, 7, -128, 200) as i64);
    let n = small(Tri { a: [1, 2, 3] }, One { v: -32767 }); for i in 0..3 { say(n.a.a[i] as i64); } say(n.b.v as i64); say(n.c as i64);
    let b0 = Big { a: [1, 2, 3, 4, 5], b: 6 }; let b = big(b0, P { x: 300, y: 1 << 40 }); say(b.a[4]); say(b.b as i64); say(b0.a[4]);
    unsafe { unit((), Empty, 77); }
    say(color(color(Color::Red)) as i64);
    let p = |i: i32| P { x: i, y: i as i64 * 1000 };
    over(p(1), p(2), p(3), p(4), p(5), 6).show();
    say(rec(5, b0));
    id(p(9), 1).show(); say(id(3u8, 2) as i64); id((), 3); say(id(b0, 4).a[2]); say(id::<fn(i64)>(say, 5) as usize as i64 & 0);
    say(deref(&-7i8) as i64); deref(&p(4)).show();
    big_frame(8000, p(2)).show();
    { let x = owns(D(10), D(20)); say(x.0 as i64); } { let _x = early(D(30), 5); early(D(31), 0); }
    clo(1).show(); clo(5).show();
    let o = Ops { f: mulp, g: Option_::Some(big), h: putchar };
    (o.f)(p(3), 4).show(); if let Option_::Some(g) = o.g { say(g(b0, p(1)).a[4]); } unsafe { (o.h)(65); }
    for f in 0..2 { TABLE[f](p(5), 2).show(); twice(TABLE[f], p(1)).show(); pick(f as i32)(p(1), 1).show(); }
    unsafe { PUT(66); PUT(10); }
    with(addp, p(1)).show();
    let q = &addp; q(p(6), 1).show();
    let v: extern "C" fn(i8, u8, i16, u16, bool, char, i64, usize, i8, u8) -> i8 = plain; say(v(-2, 254, -2, 2, false, 'a', 0, 0, -1, 255) as i64);
    early(D(1), -1);
}
