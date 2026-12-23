use std::ffi::CStr;
extern "C" { fn putchar(c: i32) -> i32; fn strlen(p: *const std::ffi::c_char) -> usize; }
fn o(x: i64) { fn d(x: u64) { if x > 9 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } } if x < 0 { unsafe { putchar(45); } } d(x.unsigned_abs()); unsafe { putchar(32); } }
const K: &CStr = match CStr::from_bytes_with_nul(b"const\0") { Ok(c) => c, Err(_) => panic!() };
struct D(i64);
impl Drop for D { fn drop(&mut self) { o(-self.0); } }
struct S { name: &'static CStr, d: Box<D> }
fn main() {
    let c = CStr::from_bytes_with_nul(b"hello\0").unwrap();
    o(c.to_bytes().len() as i64); o(c.to_bytes_with_nul().len() as i64); o(c.count_bytes() as i64); o(unsafe { strlen(c.as_ptr()) } as i64);
    o(CStr::from_bytes_with_nul(b"a\0b\0").is_err() as i64); o(CStr::from_bytes_with_nul(b"ab").is_err() as i64);
    let u = CStr::from_bytes_until_nul(b"xy\0z\0").unwrap(); o(u.to_bytes().len() as i64); o(CStr::from_bytes_until_nul(b"xy").is_err() as i64);
    let p = unsafe { CStr::from_ptr(b"back\0".as_ptr() as *const _) }; o(p.to_bytes()[3] as i64); o((p.to_str() == Ok("back")) as i64);
    o(CStr::from_bytes_with_nul(b"\xff\0").unwrap().to_str().is_err() as i64); o(c.is_empty() as i64); o((c < p) as i64); o((c == c) as i64);
    o(K.to_bytes().len() as i64); let s = S { name: K, d: Box::new(D(5)) }; o(s.name.count_bytes() as i64); let b = s.d; o(b.0);
    let e: &CStr = Default::default(); o(e.count_bytes() as i64);
}
