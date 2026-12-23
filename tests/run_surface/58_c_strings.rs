// C string literals.
use std::ffi::CStr;
const K: &CStr = c"k\xffé\u{e9}"; static T: [&CStr; 2] = [c"", cr"a\n"];
macro_rules! m { ($l:literal) => { $l }; }
fn f(c: &CStr) -> usize { match c.to_bytes() { b"abc" => 3, x => x.len() * 10 } }
fn main() { assert!(f(c"abc") == 3 && f(K) == 60 && T[0].to_bytes_with_nul() == b"\0" && f(T[1]) == 30 && f(m!(c"xy
z")) == 40); assert!(K.to_bytes_with_nul() == [107, 255, 195, 169, 195, 169, 0]); assert!(c"a" < c"b"); let p = c"abc".as_ptr(); assert!(unsafe { *p.add(3) } == 0); }
