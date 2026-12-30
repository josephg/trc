// Two arms with references of two kinds, of which the first is changed for the second, also where nobody gets to that.
enum Bt<'a> { S(&'a str), N }
fn e2(t: &Bt, b: &str, n: usize) -> usize { let s = match t { Bt::S(ref s) => s, _ => &b[n..] }; s.len() }
fn e3(t: &Bt, b: &str) -> usize { let s = match t { Bt::S(ref s) => s, _ => b }; s.len() }
fn e4(t: &Bt, b: String) -> usize { let s = match t { Bt::S(s) => s, _ => &b[1..] }; s.len() }
enum Bo<'a> { S(&'a str) }
fn e5(t: &Bo, b: String) -> usize { let s = match t { Bo::S(ref s) => s, _ => &b[1..] }; s.len() }
fn main() { println!("{} {}", e2(&Bt::S("abc"), "", 0), e2(&Bt::N, "abc", 1)); println!("{} {} {}", e3(&Bt::N, "abc"), e4(&Bt::N, "abc".into()), e5(&Bo::S("xx"), "".into())); }
