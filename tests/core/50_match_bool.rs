// `match` on a `bool` with an arm for `true` and one for `false` branches like an `if`.
extern "C" { fn putchar(c: i32) -> i32; } fn out(c: u8) -> bool { unsafe { putchar(c as i32); } true }
struct D(u8); impl Drop for D { fn drop(&mut self) { out(self.0); } } impl D { fn n(&self) -> u8 { self.0 } }
fn a(x: u32, y: u32) -> u32 { match x == y { true => 1, false => 2 } } fn b(x: u32, y: u32) -> u32 { match x < y { false => { 1 } true => 2, } } fn c(x: bool) -> &'static str { match x { true => "yes", false => "no" } }
fn d(x: bool, y: bool) -> u8 { match x && y || !x && !y { true => b'=', false => b'#' } } fn e(x: bool) -> Option<u8> { let r = match !x { true => return None, false => 7 }; Some(r) } fn f(x: &bool) -> u8 { match *x { true => 1, false => 0 } } fn f2(x: &bool) -> u8 { match x { true => 1, false => 0 } }
fn g(mut n: u32) -> u32 { let mut s = 0; loop { match n == 0 { true => break s, false => n -= 1 } match n % 2 == 0 { false => continue, true => s += n } } }
fn h(x: f64, y: f64) -> u8 { match x < y { true => 1, false => match x >= y { false => 3, true => 2 } } } fn i<T: PartialEq>(x: T, y: T) -> u8 { match x == y { true => 1, false => 0 } }
fn j(x: bool) -> u8 { match x { true if out(b'g') && !x => 1, true => 2, false => 3 } } fn k(x: bool) -> u8 { match x { true | false => 4 } } fn l(x: bool) -> u8 { match x { true => 5, _ => 6 } } fn m(x: bool) -> [u64; 4] { match x { false => [1; 4], true => [2; 4] } }
const fn n(x: u8) -> u8 { match x > 3 { true => 10, false => 20 } } const N: u8 = n(4) + n(3); fn o(x: bool) { match x { true => (), false => panic!() } } fn p(x: bool) -> u32 { match x { false => unreachable!(), true => 8 } }
fn q(x: u8) -> D { match D(x).n() == b'x' { true => D(b'1'), false => { let _d = D(b'2'); D(b'3') } } } fn r(x: bool) -> D { let v = D(b'v'); let w = match x { true => v, false => D(b'w') }; out(b'/'); w }
fn v(x: bool) -> u8 { match x { true => const {} false => return 1 } const {} 2 }
fn main() {
    assert!(v(true) == 2 && v(false) == 1);
    assert!(a(1, 1) == 1 && a(1, 2) == 2 && b(1, 1) == 1 && b(1, 2) == 2 && c(true) == "yes" && c(false) == "no"); for x in [false, true] { for y in [false, true] { assert!(d(x, y) == if x == y { b'=' } else { b'#' }); } }
    assert!(e(true) == Some(7) && e(false).is_none() && f(&true) == 1 && f(&false) == 0 && f2(&true) == 1 && f2(&false) == 0 && g(10) == 20 && h(1.0, 2.0) == 1 && h(2.0, 1.0) == 2 && h(f64::NAN, 1.0) == 3 && i("a", "a") == 1 && i(1u128, 2) == 0 && i('a', 'a') == 1);
    assert!(j(true) == 2 && j(false) == 3 && k(true) == 4 && l(false) == 6 && l(true) == 5 && m(true)[3] == 2 && m(false)[0] == 1 && N == 30 && p(true) == 8); o(true);
    drop(q(b'x')); out(b' '); drop(q(b'y')); out(b' '); drop(r(true)); out(b' '); drop(r(false)); out(b' ');
    let z = match D(b't').n() == b't' && D(b'u').n() == b'u' { true => out(b'!'), false => out(b'?') }; assert!(z); let s = match a(1, 1) == 1 { true => D(b's').n(), false => 0 } + 1; assert!(s == b't'); match { let d = D(b'k'); d.n() == 1 } { true => {} false => { out(b'n'); } }
    let mut t = 0; while match t < 5 { true => { t += 1; t != 4 } false => false } {} assert!(t == 4); let u = |x: bool| match x { true => t, false => 0 }; assert!(u(true) == 4 && u(false) == 0); let v: u64 = match t > 1 { true => 1 << 40, false => 2 }; assert!(v == 1 << 40); let w = match true { true => 1, false => 2 }; assert!(w == 1);
}
