pub trait Lc { type Cu<'c> where Self: 'c; fn load<'c>(&'c mut self) -> Self::Cu<'c>; }
pub trait Lq<C> { type Ri<'c> where C: 'c; fn il<'c>(c: &'c mut C, d: C) -> Self::Ri<'c>; }
pub struct Local;
impl<C: Lc> Lq<C> for Local { type Ri<'c> = C::Cu<'c> where C: 'c; fn il<'c>(_: &'c mut C, mut d: C) -> Self::Ri<'c> { d.load() } }
fn main() {}
