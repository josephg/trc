// edition: 2024
// What looks like a mistake that rustc has a lint for, and is none.
#![deny(warnings)]
#![deny(static_mut_refs)]
static mut COUNT: [u32; 2] = [1, 2];
static mut ONE: u32 = 1;
struct Set {
    bits: [u64; 4],
}
unsafe fn of_array(set: *mut Set) -> Option<u64> {
    unsafe { (*set).bits.get(1).copied() }
}
unsafe fn written(v: *const [u8]) -> usize {
    unsafe { (&(*v)).len() }
}
fn pairs(p: (i32, i32)) -> i32 {
    match p {
        (a, _) | (_, a) if a > 10 => a,
        _ => 0,
    }
}
fn down(n: u32) -> u32 {
    if n == 0 { 0 } else { down(n - 1) }
}
fn within(n: u8) -> bool {
    matches!(n, 0..=255) && n > 0 && n <= 254 && 1 <= n
}
fn null_later() -> bool {
    let p: *const u8 = std::ptr::null();
    p.is_null()
}
fn text(s: &str) -> usize {
    let len = s.to_string().as_str().len();
    let c = std::ffi::CString::new(s).unwrap();
    let p = c.as_ptr();
    unsafe { len + std::ffi::CStr::from_ptr(p).to_bytes().len() }
}
fn up_to_the_last(n: u128, m: i128) -> u32 {
    let n = match n {
        0..=9 => 1,
        10..=u128::MAX => 2,
    };
    match m {
        i128::MIN..=-1 => n,
        0..=i128::MAX => n + 2,
    }
}
fn bytes_of(p: *const u8) -> u8 {
    unsafe { *p }
}
fn main() {
    let mut set = Set { bits: [5; 4] };
    set.bits[1] = 6;
    let v = [1u8, 2];
    let raw = &raw const COUNT;
    unsafe {
        ONE = COUNT[0] + ONE;
        assert_eq!((of_array(&mut set), written(&v), ONE, (*raw)[1]), (Some(6), 2, 2, 2));
    }
    assert_eq!((pairs((1, 20)), down(3), within(4), null_later(), text("ab")), (20, 0, true, true, 4));
    assert_eq!((up_to_the_last(9, -1), up_to_the_last(10, 0)), (1, 4));
    assert_eq!(bytes_of(vec![7u8].as_ptr()), 7);
    if let Some(x) = Some(3) {
        assert_eq!(x, 3);
    }
    let bits: u32 = unsafe { std::mem::transmute([1u16, 0]) };
    assert_eq!(bits.to_le(), 1);
}
