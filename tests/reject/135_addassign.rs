extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait C<T> { fn conv(self) -> T; }
impl C<u8> for bool { fn conv(self) -> u8 { 65 } }
impl C<u32> for bool { fn conv(self) -> u32 { 65 } }
 fn main() { let mut x = true.conv(); x += 1; p(66); }
