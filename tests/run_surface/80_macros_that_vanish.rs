// A block ends with the value of a macro although other macros follow, which make nothing. `matches!` with alternatives. Numbers without a type cast to pointers.
macro_rules! pick { ($(if #[cfg($m:meta)] { $($t:tt)* }) else * else { $($e:tt)* }) => { pick! { @ () ; $((($m) ($($t)*)),)* (() ($($e)*)), } };
    (@ ($($n:meta,)*) ;) => {};
    (@ ($($n:meta,)*) ; (($($m:meta),*) ($($t:tt)*)), $($r:tt)*) => { #[cfg(all($($m,)* not(any($($n),*))))] pick! { = $($t)* } pick! { @ ($($n,)* $($m,)*) ; $($r)* } };
    (= $($t:tt)*) => { $($t)* } }
macro_rules! none { ($($t:tt)*) => {} }
fn a(x: f32) -> f32 { pick! { if #[cfg(any())] { x.nothing() } else { x + 1.0 } } }
fn b(x: u8) -> u8 { let y = x; pick! { if #[cfg(all())] { let z = y + 1; z * 2 } else { nothing(y) } } none! { 1 } none! {} }
fn c() -> [i32; 2] { pick! { if #[cfg(any())] { 5 } else if #[cfg(all())] { let s = [1, 2]; s } else { 7 } } #[cfg(any())] none!(x); }
fn d(c: char) -> bool { matches!(c, | 'a' | 'b') }
fn main() {
    println!("{} {} {:?} {}", a(1.5), b(3), c(), d('b'));
    let x = 5; let p = x as *const u8; let _: i16 = x; let y = 7; println!("{:?} {:?} {:?} {:?} {:?}", p, 3 as *const u8, y as *const u8, !0 as *mut u8, (!0 & 5) as *const u16);
}
