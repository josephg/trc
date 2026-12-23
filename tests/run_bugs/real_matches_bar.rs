fn is(c: char) -> bool { matches!(c, | 'a' | 'b') }
macro_rules! byte_map { ($($p:tt)+) => {{ const fn make() -> [bool; 256] { let mut t = [false; 256]; let mut i = 0; while i < 256 { t[i] = matches!(i as u8, $($p)+); i += 1; } t } make() }} }
static M: [bool; 256] = byte_map!(b'!'..=0x7e | 0x80..=0xFF);
fn main() { println!("{} {} {}", is('a'), is('c'), M[33]); }
