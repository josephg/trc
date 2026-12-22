// One file as two modules: two sets of items, types and statics; children are loaded twice as well.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[path = "shared.rs"] mod a;
#[path = "shared.rs"] mod b;
mod shared;
mod other { #[path = "../shared.rs"] pub mod c; pub mod here; }
trait Id { fn id(&self) -> i64; }
impl Id for a::S { fn id(&self) -> i64 { 1 } }
impl Id for b::S { fn id(&self) -> i64 { 2 } }
fn main() {
    a::inc(); a::inc(); b::inc(); shared::inc(); shared::inc(); shared::inc(); other::c::inc();
    p(a::inc()); p(b::inc()); p(shared::inc()); p(other::c::inc()); p(a::S.id()); p(b::S.id()); p(other::here::N);
}
