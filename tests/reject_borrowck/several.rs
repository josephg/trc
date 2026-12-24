// Each of these is wrong: the first in the text is reported, whichever thread is done first.
fn a(s: String, f: bool) { if f { drop(s); } let n: usize = (0..300).map(|x| x * 2).sum(); println!("{n}"); drop(s); }
fn b() -> i32 { let x: i32; x + 1 }
mod m { pub fn c<T>(t: T) -> (T, T) { (t, t) } }
fn d(v: Vec<u8>) { for _ in 0..2 { drop(v); } }
fn main() { let s = String::new(); let c = move || s.len(); c(); println!("{s}"); a(String::new(), true); b(); m::c(1); d(vec![]); }
