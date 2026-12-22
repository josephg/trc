// 128-bit numbers and floats in `const { }` and behind references that live on.
extern "C" { fn exit(c: i32) -> !; }
static W: &i128 = &-5;
fn five() -> &'static i128 { &5 }
fn big() -> &'static u128 { &0x1_0000_0000_0000_0000 }
fn big2() -> &'static u128 { &(1 << 100) }
fn fl() -> &'static f32 { &1.5 }
fn fl2() -> &'static f64 { &(1.5 * 2.0) }
fn neg() -> &'static f64 { &-2.5 }
fn tup() -> &'static (i128, f64, u8) { &(7, 2.0, 3) }
fn arr() -> &'static [u128] { &[1, 2, 3 + 4] }
fn inf() -> &'static f64 { &(1.0 / 0.0) }
fn c128() -> u128 { const { 1 << 90 } }
fn cf() -> f64 { const { 1.0 / 4.0 } }
fn ck(b: bool, c: i32) { if !b { unsafe { exit(c) } } }
fn g<T: Copy>(x: T) -> i128 { let _ = x; const { 1 << 77 } }
struct P(i128, f32);
fn p() -> &'static P { &P(9, 0.25) }
fn main() {
    ck(*W == -5, 1); ck(*five() == 5, 2); ck(*big() >> 64 == 1, 3); ck(*big2() >> 99 == 2, 4);
    ck(*fl() == 1.5, 5); ck(*fl2() == 3.0, 6); ck(*neg() == -2.5, 7);
    ck(tup().0 == 7 && tup().1 == 2.0 && tup().2 == 3, 8);
    ck(arr()[2] == 7 && arr().len() == 3, 9); ck(*inf() > 1e300, 10);
    ck(c128() >> 90 == 1, 11); ck(cf() == 0.25, 12); ck(g(1u8) >> 77 == 1, 13);
    ck(p().0 == 9 && p().1 == 0.25, 14);
    let a: i128 = 3; let b = const { -7 }; ck(a + b == -4, 15);
    let r = &12; let s: i128 = *r; ck(s == 12, 16);
    let m: &'static i128 = &(3 * 4 - 20); ck(*m == -8, 17);
}
