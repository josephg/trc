pub trait Lc { type Cu<'c> where Self: 'c; fn load<'c>(&'c mut self) -> Self::Cu<'c>; }
pub trait Lq<C> { type Ri<'c> where C: 'c; fn il<'c>(c: &'c mut C, d: C) -> Self::Ri<'c>; fn im<'c, 'd>(c: &'c mut C, d: &'d mut C) -> Self::Ri<'c>; }
pub struct Good; pub struct Local; pub struct Other;
impl<C: Lc> Lq<C> for Good { type Ri<'c> = C::Cu<'c> where C: 'c; fn il<'c>(c: &'c mut C, _: C) -> Self::Ri<'c> { c.load() } fn im<'c, 'd>(c: &'c mut C, _: &'d mut C) -> Self::Ri<'c> { c.load() } }
fn main() {}
