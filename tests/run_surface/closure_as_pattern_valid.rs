fn a(s: &str) -> &str { s.trim_end_matches(|c: char| c.is_numeric()) }
fn b(s: &str) -> &str { s.trim_end_matches(char::is_numeric) }
fn c<'a>(s: &'a str, t: &str) -> &'a str { s.trim_end_matches(t) }
fn d(s: &str) -> usize { let n = '3'; s.trim_end_matches(|c| c == n).len() }
fn main() {}
