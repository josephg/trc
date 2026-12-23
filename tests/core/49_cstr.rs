// `CStr` from bytes and pointers.
extern "C" { fn abort() -> !; }
use std::ffi::{c_char, c_str::FromBytesWithNulError, CStr};
const HI: &CStr = match CStr::from_bytes_with_nul(b"hi\0") { Ok(s) => s, Err(_) => panic!() };
const LEN: usize = HI.count_bytes();
static NAMES: [&CStr; 2] = [HI, unsafe { CStr::from_bytes_with_nul_unchecked(b"\0") }];
#[derive(PartialEq, Debug)] struct Named<'a> { name: &'a CStr, n: u8 }
fn check(n: u32, x: bool) { if !x { let _ = [0u8; 1][n as usize]; unsafe { abort() } } }
fn hash<T: std::hash::Hash + ?Sized>(t: &T) -> u64 { struct H(u64); impl std::hash::Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0 * 31 + *x as u64 + 1; } } } let mut h = H(0); t.hash(&mut h); std::hash::Hasher::finish(&h) }
fn main() {
    check(1, LEN == 2 && [0u8; LEN].len() == 2);
    check(2, std::mem::size_of::<&CStr>() == 2 * std::mem::size_of::<usize>() && std::mem::size_of_val(HI) == 3 && std::mem::align_of_val(HI) == 1);
    check(3, HI.to_bytes() == b"hi" && HI.to_bytes_with_nul() == b"hi\0" && HI.to_str() == Ok("hi"));
    let p: *const c_char = HI.as_ptr(); let s = unsafe { CStr::from_ptr(p.add(1)) };
    check(4, s.to_bytes() == b"i" && s.count_bytes() == 1 && !s.is_empty() && NAMES[1].is_empty());
    check(5, CStr::from_bytes_with_nul(b"a\0b\0") == Err(FromBytesWithNulError::InteriorNul { position: 1 }) && CStr::from_bytes_with_nul(b"ab") == Err(FromBytesWithNulError::NotNulTerminated));
    let long = *b"a long text, longer than a few words of the machine\0behind"; let l = CStr::from_bytes_until_nul(&long).unwrap();
    check(6, l.count_bytes() == 51 && l == unsafe { CStr::from_ptr(l.as_ptr()) } && l != HI && HI > l && s > HI); check(7, CStr::from_bytes_until_nul(b"none").is_err());
    check(8, &HI[1..] == s && &HI[2..] == <&CStr>::default()); check(9, unsafe { CStr::from_ptr(b"\xff\0".as_ptr().cast()) }.to_str().is_err());
    check(10, hash(HI) == hash(NAMES[0]) && hash(HI) != hash(s)); check(11, Named { name: HI, n: 1 } == Named { name: NAMES[0], n: 1 } && Named { name: HI, n: 1 } != Named { name: s, n: 1 });
    let a: &CStr = HI.as_ref(); check(12, a.cmp(s) == std::cmp::Ordering::Less);
    HI[3..].count_bytes();
}
