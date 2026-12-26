struct Ser<'a> { from: &'a str, sign: Option<String> } struct S1<'a> { from: &'a str, sign: String }
fn a(mut to: Option<String>) -> Option<String> { let ser = Ser { from: to.as_deref().unwrap_or(""), sign: None }; to = ser.sign; to }
fn b(mut to: Option<String>) -> Option<String> { let ser = Ser { from: to.as_deref().unwrap_or(""), sign: None }; to = None; to }
fn c(mut to: String) -> String { let ser = S1 { from: &to, sign: String::new() }; let s = ser.sign; to = s; to }
fn d(mut to: String) -> String { let ser = S1 { from: &to, sign: String::new() }; to = ser.sign; to }
fn f(mut to: String) -> usize { let ser = S1 { from: &to, sign: String::new() }; to = ser.sign; 1 }
fn h(mut to: String) -> usize { let ser = S1 { from: &to, sign: String::new() }; to = ser.from.to_string(); 1 }
fn main() {}
