use bstr::{ByteSlice, ByteVec};
fn main() {
    let s = &b"foo bar \xffbaz \xe2\x98\x83 quux"[..]; println!("{:?} {}", s.as_bstr(), s.to_str_lossy()); println!("{:?} {:?} {:?}", s.find("bar"), s.rfind("a"), s.find_byteset(b"zx"));
    println!("{:?}", s.fields_with(|c| c.is_whitespace()).map(|f| f.as_bstr()).collect::<Vec<_>>()); println!("{:?}", s.split_str(" ").map(|f| f.len()).collect::<Vec<_>>()); println!("{:?}", s.char_indices().filter(|c| c.2 > 'r').collect::<Vec<_>>());
    println!("{:?}", b"a\r\nb\n\nc".lines().map(|l| l.as_bstr()).collect::<Vec<_>>()); println!("{:?} {:?}", s.replace("ba", "XY").as_bstr(), s.to_ascii_uppercase().as_bstr()); let mut v = Vec::from("abc"); v.push_char('☃'); v.push_str("xyz"); println!("{:?} {:?}", v.pop_char(), v.as_bstr());
    println!("{:?} {:?}", b"  trim ".trim_with(|c| c == ' ').as_bstr(), Vec::unescape_bytes(r"a\x62\n\xE2").escape_bytes().to_string()); println!("{:?}", s.find_iter("a").collect::<Vec<_>>());
}
