// lifetime

fn g<'a>(b: std::slice::Iter<'_, u8>, f: Box<dyn FnMut(&u8) -> Option<&'a str> + 'a>) -> Option<&'static str> { b.map(f).next().unwrap() } //~ ERROR
fn main() {}
