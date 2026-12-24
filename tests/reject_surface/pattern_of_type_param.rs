trait T<A> { fn f(&self, a: A) -> u8; }
struct S { b: B }
struct B { n: u8 }
impl<B> T<B> for S {
    fn f(&self, _: B) -> u8 {
        match self.b { B { n } => n } //~ ERROR found type parameter `B`
    }
}
fn main() {}
