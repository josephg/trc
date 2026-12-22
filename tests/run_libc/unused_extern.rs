extern "C" { fn nosuch(); fn putchar(c: i32) -> i32; fn also_nosuch(x: *const u8) -> i32; fn abs(x: i32) -> i32; fn labs(x: i64) -> i64; fn toupper(c: i32) -> i32; }
mod m { extern "C" { pub fn putchar(c: i32) -> i32; pub fn nosuch2(); } }
fn never<T>() { unsafe { nosuch(); } }
trait T { const F: unsafe extern "C" fn(i32) -> i32; } struct A; impl T for A { const F: unsafe extern "C" fn(i32) -> i32 = abs; }
static TAB: [unsafe extern "C" fn(i32) -> i32; 1] = [toupper];
fn via<X: T>(x: i32) -> i32 { unsafe { (X::F)(x) } }
fn main() { let f = labs as unsafe extern "C" fn(i64) -> i64; unsafe { m::putchar(via::<A>(-65)); putchar(f(-66) as i32); (TAB[0])(97); putchar((TAB[0])(99)); putchar(10); } }
