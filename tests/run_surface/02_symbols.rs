// Names for the linker: fns of the program called through declarations, and other names for those from outside.
#[link(name = "c")]
extern "C" {
    #[link_name = "putchar"] fn out(c: i32) -> i32;
    fn shown(x: i64, y: u8) -> i64;
    #[link_name = "three times"] fn thrice(x: i32) -> i32;
}
fn put(n: i64) { if n < 0 { unsafe { out(45); } return put(-n); } if n > 9 { put(n / 10); } unsafe { out(48 + (n % 10) as i32); } }
fn say(n: i64) { put(n); unsafe { out(10); } }

#[no_mangle]
pub extern "C" fn twice(x: i32) -> i32 { x * 2 }
#[export_name = "three times"]
extern "C" fn other(x: i32) -> i32 { x * 3 }
#[unsafe(no_mangle)]
fn plain() -> i64 { 4 }
struct S;
impl S { #[no_mangle] pub extern "C" fn shown(x: i64, y: u8) -> i64 { say(x); y as i64 - 200 } }
#[no_mangle]
static TABLE: [u8; 2] = [1, 2];
mod m { extern "C" { pub fn twice(x: i32) -> i32; } #[cfg_attr(all(), export_name = "twice2")] pub extern "C" fn twice2(x: i32) -> i32 { x * 20 } }

trait Tr { extern "C" fn f(&self, x: u8) -> u8; unsafe extern "C" fn g(x: i32) -> i32 { x + 1 } }
impl Tr for S { #[export_name = "S::f"] extern "C" fn f(&self, x: u8) -> u8 { x ^ 0xff } }
extern "C" { #[link_name = "S::f"] fn method(s: &S, x: u8) -> u8; }
fn both<T: Tr>(t: &T) -> i64 { t.f(200) as i64 * 100 + unsafe { T::g(6) as i64 } }

fn main() {
    say(both(&S));
    say(unsafe { method(&S, 1) } as i64);
    unsafe {
        say(m::twice(21) as i64);
        say(thrice(5) as i64);
        say(self::thrice(6) as i64);
        say(shown(-9, 250));
        let f: unsafe extern "C" fn(i32) -> i32 = m::twice;
        say(f(8) as i64);
    }
    say(other(1) as i64 + plain() + TABLE[1] as i64);
    say(m::twice2(1) as i64);
}
