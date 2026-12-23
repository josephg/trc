use std::ffi::CStr;
fn main() { let c = CStr::from_bytes_with_nul(b"a\"b\n\xc3\xa9\xff\x01\0").unwrap(); println!("{:?} {:?}", c, CStr::from_bytes_with_nul(b"a").unwrap_err()); println!("{}", CStr::from_bytes_until_nul(b"a").unwrap_err());
 for x in b"ab\xffc\xe2\x82".utf8_chunks() { println!("{:?} {:?}", x.valid(), x.invalid()); } println!("{} {}", b'\n'.escape_ascii(), 200u8.escape_ascii()); println!("{}", CStr::from_bytes_with_nul(b"a\0b\0").unwrap_err()); }
