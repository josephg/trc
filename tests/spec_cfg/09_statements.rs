// Statements: `let` of all forms, expressions, blocks, loops, macros, items after them; also the last one before the tail.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! m { ($e:expr) => { p($e) } }
fn f() -> i64 {
    #[cfg(off)] let x: Missing<u8, u8> = nope(1, 2);
    #[cfg(not(off))] let x = 1;
    #[cfg(off)] let x = { let y = 3; y };
    #[cfg(off)] let Some(x) = x else { return nope };
    #[cfg(off)] (x += 5);
    #[cfg(off)] nope.call::<A, B>(1, |x| x, [1; 2]);
    #[cfg(off)] return 7;
    #[cfg(off)] { return 8; }
    #[cfg(off)] if x > 0 { return 9; } else if x < 0 { return 10; } else { return 11; }
    #[cfg(off)] match x { 1 => { return 12 } _ => return 13 }
    #[cfg(off)] loop { return 14; }
    #[cfg(off)] while x > 0 { return 15; }
    #[cfg(off)] for i in 0..3 { return i; }
    #[cfg(off)] unsafe { return 16; }
    #[cfg(off)] m!(99);
    #[cfg(off)] m! { 98 }
    #[cfg(not(off))] m!(x + 1);
    #[cfg(not(off))] if x == 1 { p(3); }
    #[cfg(not(off))] { let x = 4; p(x); }
    #[cfg(not(off))] for i in 5..7 { p(i); }
    let mut z = x;
    #[cfg(all())] { z += 6; }
    #[cfg(off)] ();
    z
}
fn main() { p(f()); #[cfg(off)] p(1); #[cfg(not(off))] p(8); #[cfg(off)] { nope } }
