trait Nd<'a, J: Js> {} trait Js { type Node<'a>: Nd<'a, Self> where Self: Sized; type SB; fn w<T>(b: &mut Self::SB, s: &str, f: impl FnOnce(Self::Node<'_>) -> T) -> T where Self: Sized; }
struct SJ; #[derive(Debug)] struct V(String); impl<'a> Nd<'a, SJ> for &'a V {}
impl Js for SJ { type Node<'a> = &'a V; type SB = V; fn w<T>(b: &mut V, s: &str, f: impl FnOnce(&V) -> T) -> T { b.0 = s.into(); f(b) } }
fn main() { println!("{}", SJ::w(&mut V("".into()), "abc", |v| v.0.len())); }
