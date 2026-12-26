// E0506
struct Ser<'a> { from: &'a str, sign: Option<String> } struct S1<'a> { from: &'a str, sign: String }
fn e(mut to: String) -> String { let ser = S1 { from: &to, sign: String::new() }; to = ser.sign; println!("{}", ser.from); to } //~ ERROR
fn main() {}
