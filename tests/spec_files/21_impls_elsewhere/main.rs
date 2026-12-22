// Inherent impls and trait impls in other files than the type and the trait.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod types;
mod traits;
mod impls;
use traits::Show;
fn main() {
    let a = types::Pt { x: 3, y: 4 };
    p(a.norm()); p(a.show()); p(5i64.show()); p((types::Pt { x: 1, y: 1 }, 2i64).show()); p(types::Pt::ORIGIN.x); p(traits::twice(&a)); p(<types::Pt as Show>::K);
    p(types::E::B(6).show());
}
