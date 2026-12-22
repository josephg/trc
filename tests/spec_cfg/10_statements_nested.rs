// Statements that are off inside loops, closures, arms, blocks of `let .. else`; `let` that is off uncovers an outer variable.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn main() {
    let x = 1;
    { #[cfg(off)] let x = 2; p(x); #[cfg(all())] let x = 3; p(x); }
    for i in 0..3 { #[cfg(off)] continue; #[cfg(not(off))] if i == 1 { continue; } p(i * 10); }
    let f = |a: i64| { #[cfg(off)] let a = 0; #[cfg(all())] let a = a + 1; a * 2 };
    p(f(4));
    match x { 1 => { #[cfg(off)] p(100); #[cfg(all())] p(11); } _ => { #[cfg(off)] p(nope); } }
    let (a, 1) = (12, x) else { #[cfg(off)] p(1); return; };
    p(a);
    let mut n = 0;
    loop { #[cfg(off)] break; n += 1; #[cfg(all())] if n == 3 { break; } }
    p(n);
    let y = { #[cfg(off)] let x = 50; x + 20 }; p(y);
}
