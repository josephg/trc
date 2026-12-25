// A closure without a name that is called has no receiver: that of the last method, here of another fn with `self`, is not asked.
struct Seven(Box<usize>);
fn adder(s: Seven) -> impl Fn(usize) -> usize { move |n| *s.0 + n }
struct A(Vec<u8>);
impl A { fn first(&self) -> usize { self.0.len() } }
fn free(n: usize) -> usize { let r = adder(Seven(Box::new(7)))(n); r }
fn main() { println!("{} {}", A(vec![7]).first(), free(2)); }
