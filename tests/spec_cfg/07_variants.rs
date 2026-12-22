// Variants: what is off takes no discriminant; exhaustiveness goes by what is left.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[derive(Clone, Copy)] enum E { A, #[cfg(off)] B, C, #[cfg(off)] D = 100, F, #[cfg(not(off))] G = 10, #[cfg(off)] H { x: Missing }, I }
enum L { #[cfg(off)] A(u8), B, #[cfg(off)] C(u8) }
fn main() {
    p(E::A as i64); p(E::C as i64); p(E::F as i64); p(E::G as i64); p(E::I as i64);
    let e = E::F;
    p(match e { E::A => 1, #[cfg(off)] E::B => 2, E::C => 3, E::F => 4, E::G => 5, #[cfg(off)] E::H { .. } => 6, E::I => 7 });
    match L::B { L::B => p(8) }
}
