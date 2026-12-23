fn big() -> i64 { 0x1_8000_0001 }
trait D { fn d() -> Self; } impl D for i64 { fn d() -> i64 { big() } } impl D for isize { fn d() -> isize { big() as isize } } impl D for u64 { fn d() -> u64 { 0x1_8000_0001 } }
fn main() {
    let mut y = 1; let mut i = 0; while i < 32 { y = y * 2; i += 1; } let z = y as i64; let u = y as u64; let k: i64 = y; assert!(z == 0x1_0000_0000 && u == 0x1_0000_0000 && k == z);
    let mut a = 3; a = a << 31; let b = a as isize as i64; let c = a as i32; let e: i64 = a; assert!(b == if isize::BITS == 64 { e } else { c as i64 } && e == 0x1_8000_0000 && c == i32::MIN);
    let x = D::d(); let f = 0; let g = f as i64; let h: i64 = x; assert!(h == big() && g == 0);
}
