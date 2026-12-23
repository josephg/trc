// Lists of lifetimes, and patterns of `for`, in all their forms.
type A = for<'a, 'b> fn(&'a u8, &'b u8) -> u8; type B = for<> fn() -> u8; type C = Option<for<'x,> fn(&'x u8) -> u8>;
fn f<'a, 'b, T>(t: T) -> u8 where 'a: 'b, 'b:, for<'c, 'd> T: Fn(&'c u8, &'d u8) -> u8, { t(&1, &2) }
fn g<F>(f: F) -> u8 where F: for<'a> Fn(&'a u8) -> u8 { f(&9) }
struct S { a: u8, b: u8 }
fn main() {
    let a: A = |x, y| x + y; let b: B = || 4; let c: C = Some(|x| *x);
    assert!(a(&1, &2) == 3 && b() == 4 && c.unwrap()(&5) == 5 && f(a) == 3 && g(|x| *x) == 9);
    let mut n = 0; for (i, j) in [(1, 2), (3, 4)] { n += i * j; } for S { #[cfg(all())] a, .. } in [S { a: 1, b: 2 }] { n += a as i32; } for _ in 0..2 { n += 1; } for ref x in 0..3 { n += *x; } for &x in &[1, 2] { n += x; } for mut x in 0..2 { x += 1; n += x; }
    assert!(n == 14 + 1 + 2 + 3 + 3 + 3); let _ = S { a: 1, b: 2 }.b;
}
