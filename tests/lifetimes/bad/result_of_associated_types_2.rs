pub trait Lc { type Cu<'c> where Self: 'c; fn load<'c>(&'c mut self) -> Self::Cu<'c>; }
pub trait Lq<C> { type Ri<'c> where C: 'c; fn im<'c, 'd>(c: &'c mut C, d: &'d mut C) -> Self::Ri<'c>; }
pub struct Other;
impl<C: Lc> Lq<C> for Other { type Ri<'c> = C::Cu<'c> where C: 'c; fn im<'c, 'd>(_: &'c mut C, d: &'d mut C) -> Self::Ri<'c> { d.load() } }
fn main() {}
