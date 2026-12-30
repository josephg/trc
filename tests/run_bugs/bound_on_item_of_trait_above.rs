trait MaybeA { const N: u8; } mod attr { pub trait Attribute { const BASE: u8 = 1; } pub trait FlagAttribute: Attribute { const M: u8 = 2; } }
mod quote { pub trait ToTokens { fn tt(&self) -> u8 { 1 } } } struct LB; struct MA<T>(T);
trait AttributeMeta: quote::ToTokens { type Meta: attr::Attribute; }
trait FlagAttribute: AttributeMeta where Self::Meta: attr::FlagAttribute, { fn arg(&self) -> &MA<LB>; fn has(&self) -> bool { let _ = self.arg(); true } }
macro_rules! fl { ($($n:ident),*) => { $( struct $n(MA<LB>); impl quote::ToTokens for $n {} impl AttributeMeta for $n { type Meta = Me; } impl FlagAttribute for $n { fn arg(&self) -> &MA<LB> { &self.0 } } )* } } struct Me; impl attr::Attribute for Me {} impl attr::FlagAttribute for Me {} fl!(A, B);
struct AMO<A>(Vec<A>); impl<A> AMO<A> where A: FlagAttribute, A::Meta: attr::FlagAttribute { fn f(self) -> (u8, bool) { (<A::Meta as attr::FlagAttribute>::M + <A::Meta as attr::Attribute>::BASE, self.0[0].has()) } }
fn main() { println!("{:?} {:?}", AMO(vec![A(MA(LB))]).f(), AMO(vec![B(MA(LB))]).f()); }
