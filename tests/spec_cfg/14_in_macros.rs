// Attributes in bodies and arguments of macros; `$(#[$a:meta])*`; items and statements that the expansion cuts out.
// flags: --cfg on
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! two { ($n:ident, $a:expr, $b:expr) => { #[cfg(on)] fn $n() -> i64 { $a } #[cfg(not(on))] fn $n() -> i64 { $b } } }
two!(f, 1, nope());
macro_rules! fwd { ($($(#[$a:meta])* $v:vis $k:ident $n:ident = $e:expr;)*) => { $($(#[$a])* $v fn $n() -> i64 { $e })* } }
fwd! { #[cfg(on)] pub it g = 2; #[cfg(off)] it g = nope; #[allow(dead_code)] #[cfg(not(off))] it h = 3; #[cfg_attr(on, cfg(off))] it h = nope; }
macro_rules! st { ($($i:item)*) => { $($i)* } }
st! { #[cfg(off)] struct S; #[cfg(on)] struct S { #[cfg(off)] a: Nope, #[cfg(on)] a: i64 } #[cfg(off)] use nope::S; }
macro_rules! when { ($c:meta, $a:block, $b:block) => { { #[cfg($c)] { $a } #[cfg(not($c))] { $b } } } }
macro_rules! val { ($($c:tt)*) => { cfg!($($c)*) as i64 } }
macro_rules! arms { ($e:expr) => { match $e { #[cfg(off)] 1 => 100, #[cfg(on)] 1 => 8, _ => 9 } } }
macro_rules! name { ($n:ident) => { cfg!($n) as i64 * 2 + cfg!(k = "v") as i64 } }
macro_rules! def { ($n:ident $(if $c:ident)?) => { $(#[cfg($c)])? fn $n() -> i64 { 13 } } }
def!(i if on); def!(i if off); def!(j);
fn main() {
    p(f()); p(g()); p(h()); p(S { a: 4 }.a); when!(on, { p(5) }, { nope() }); when!(all(on, not(on)), { nope() }, { p(6) });
    p(val!(on) + val!(off) + val!(any(on, off)) + val!(not(k = "v"))); p(arms!(1)); p(arms!(2)); p(name!(on)); p(name!(off)); p(i()); p(j());
    macro_rules! stm { ($($s:stmt;)*) => { $($s;)* } }
    stm! { #[cfg(off)] let a = nope; #[cfg(on)] let a = 10; p(a); }
}
