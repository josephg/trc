pub trait Lc<B> { type Cu<'c, 'q> where Self: 'c; fn load<'c, 'q>(&'c mut self, q: &'q str) -> Result<Self::Cu<'c, 'q>, String>; }
pub struct Li<C>(C);
pub trait Lq<'q, C, B> { type Ri<'c> where C: 'c; fn il(self, c: &mut C) -> Result<Self::Ri<'_>, String>; }
impl<'q, C: Lc<B>, B> Lq<'q, C, B> for &'q str { type Ri<'c> = Li<<C as Lc<B>>::Cu<'c, 'q>> where C: 'c; fn il(self, c: &mut C) -> Result<Self::Ri<'_>, String> { let s = String::new(); Ok(Li(c.load(&s)?)) } }
fn main() {}
