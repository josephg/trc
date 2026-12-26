// E0506
struct Ser<'a> { from: &'a str, sign: Option<String> } struct S1<'a> { from: &'a str, sign: String }
fn g(mut to: String) -> usize { let ser = S1 { from: &to, sign: String::new() }; let r = &ser; to = ser.sign.clone(); r.from.len() } //~ ERROR
fn main() {}
