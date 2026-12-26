
fn a() {}
fn b<'a>(t: &str, r: impl Fn(u8) -> Option<&'a str>) -> Option<&'a str> { t.bytes().filter_map(&r).next() }
fn d<'a, F: FnMut(u8) -> Option<&'a str>>(t: &str, mut r: F) -> Option<&'a str> { t.bytes().filter_map(&mut r).next() }
fn f<'a>(b: std::slice::Iter<'_, u8>, f: Box<dyn FnMut(&u8) -> Option<&'a str> + 'a>) -> Option<&'a str> { b.map(f).next().unwrap() }
fn main() {}
