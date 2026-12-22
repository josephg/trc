extern "C" { fn putchar(c: i32) -> i32; }
#[repr(transparent)] #[derive(Clone, Copy)] struct Q(u64);
#[repr(transparent)] #[derive(Clone, Copy)] struct I(i32);
extern "C" fn q(x: Q, i: I) -> Q { Q(x.0 + i.0 as u64) }
fn main() { unsafe { putchar(q(Q(60), I(5)).0 as i32); putchar(10); } }
