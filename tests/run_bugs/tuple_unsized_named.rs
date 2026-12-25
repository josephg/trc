// Types that end in something without a size, named in signatures only: no value of such a tuple can be made.
trait Say { fn say(&self) -> String; } impl Say for u64 { fn say(&self) -> String { format!("u64 {self}") } }
fn a(s: &(u8, str)) -> usize { s.1.len() + s.0 as usize }
fn b(s: &(u8, dyn Say)) -> String { s.1.say() }
type T<'a> = &'a (u8, [u16]);
fn c(s: T) -> usize { std::mem::size_of_val(s) + s.1.len() }
fn d<S: ?Sized>(_: *const (u8, S)) {}
struct W<S: ?Sized>((u8, S));
fn e<S: ?Sized + Say>(s: &W<S>) -> String { s.0.1.say() }
fn main() { let _ = (a as fn(&(u8, str)) -> usize, b as fn(&(u8, dyn Say)) -> String, c as fn(T) -> usize); d(&(1, 2)); println!("{}", e(&W((1, 5u64)))); }
