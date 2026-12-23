mod m { pub struct P(u8);
const _: () = { struct Pr { f: u8 } impl P { pub(super) fn project(&self) -> Pr { Pr { f: self.0 } } } };
impl P { pub fn new() -> Self { P(3) } pub fn go(&self) -> u8 { self.project().f } } }
fn main() { println!("{}", m::P::new().go()); }
