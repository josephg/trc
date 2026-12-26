// lifetime

fn c<'a>(t: &str, r: impl Fn(u8) -> Option<&'a str>) -> Option<&'static str> { t.bytes().filter_map(&r).next() } //~ ERROR
fn main() {}
