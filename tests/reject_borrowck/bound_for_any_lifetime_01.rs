// E0515
pub fn both<T: Copy>(t: T) -> impl Fn() -> (T, T) { move || (t, t) }
pub fn deep(k: i32) -> impl Fn() -> Option<Box<dyn Fn(i32) -> i32>> { move || Some(Box::new(move |x| x + k)) }
fn e<'s>() -> &'s str { let s = String::new(); let r = both(&s[..])().1; r } //~ E0515
fn main() {}
