// lifetime

fn e<'a, F: FnMut(u8) -> Option<&'a str>>(t: &str, mut r: F) -> Option<&'static str> { t.bytes().filter_map(&mut r).next() } //~ ERROR
fn main() {}
