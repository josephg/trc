// All forms of predicates, with and without trailing commas, nested, empty.
// flags: --cfg on --cfg 'k="v"' --cfg 'k="w"'
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn b(x: bool) -> i64 { if x { 1 } else { 0 } }
#[cfg(on)] const A: i64 = 1; #[cfg(not(on))] const A: i64 = 0;
#[cfg(all(on, k = "v", k = "w",))] const B: i64 = 1; #[cfg(not(all(on, k = "v", k = "w")))] const B: i64 = 0;
#[cfg(any(off, k = "x"))] const C: i64 = 1; #[cfg(not(any(off, k = "x",)))] const C: i64 = 0;
#[cfg(true)] const D: i64 = 1; #[cfg(false)] const D: i64 = 0;
#[cfg(all())] const E: i64 = 1; #[cfg(any())] const E: i64 = 0;
#[cfg(not(all(not(any(on, off)), true)))] const F: i64 = 1; #[cfg(all(not(any(on, off)), true))] const F: i64 = 0;
#[cfg(k)] const G: i64 = 1; #[cfg(not(k))] const G: i64 = 0;
fn main() {
    p(A); p(B); p(C); p(D); p(E); p(F); p(G);
    p(b(cfg!(on))); p(b(cfg!(k = "w"))); p(b(cfg!(k = "x"))); p(b(cfg!(k))); p(b(cfg!(all(on, not(off),),))); p(b(cfg!(any()))); p(b(cfg!(all()))); p(b(cfg!(true) && !cfg!(false)));
    if cfg!(on) && !cfg!(off) { p(2); }
}
