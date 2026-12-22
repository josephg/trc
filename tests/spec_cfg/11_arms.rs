// Arms of `match`, with guards, blocks, no comma after a block, closures and generics with commas.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn f(n: i64) -> i64 {
    match n {
        #[cfg(off)] 1 => 100,
        #[cfg(off)] 1 if n > nope::<A, B>(1, 2) => { 100 }
        #[cfg(off)] 1 => if n > 0 { 100 } else { 101 }
        #[cfg(off)] 1 => match n { 1 => 100, _ => 101 }
        #[cfg(off)] 1 | 2 => |a, b| a + b,
        #[cfg(off)] Missing { a, .. } | Other(1..=3, _) => (1, 2, [3, 4]),
        #[cfg(not(off))] 1 => 10,
        #[cfg(all())] 2 if n > 5 => 0,
        #[cfg(off)] 2 => {}
        #[cfg(all())] 2 => { 20 }
        3 => 30, #[cfg(off)] 4 => 100, 4 => 40,
        #[cfg(off)] _ => 100,
        _ => 50,
        #[cfg(off)] _ => unreachable
    }
}
fn main() { p(f(1)); p(f(2)); p(f(3)); p(f(4)); p(f(5)); }
