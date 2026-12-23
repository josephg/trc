struct P<F>(F, u8);
impl<F> P<F> { const fn a(self) -> u8 { self.1 } }
struct Z; impl Drop for Z { fn drop(&mut self) {} }
fn main() { P(1, 2).a(); }
