// In an impl: `type Z = Alias<<Wrap<Core> as User>::Kind>`, where the alias asks for a type of that.
use std::ops::Add;
trait Sealed { type Over; const N: &'static str; }
trait Kind: Sealed {}
struct Eager; impl Sealed for Eager { type Over = U0; const N: &'static str = "eager"; } impl Kind for Eager {}
struct U0; struct U64; impl Add<U0> for U64 { type Output = U64; fn add(self, _: U0) -> U64 { U64 } }
trait Size { const S: usize; } impl Size for U64 { const S: usize = 64; }
type Sum<A, B> = <A as Add<B>>::Output;
type SerSize<BS, K> = Sum<BS, <K as Sealed>::Over>;
trait BlockUser { type Block; }
trait Small: BlockUser { type Small; } impl<T: BlockUser> Small for T where T::Block: Size { type Small = T::Block; }
trait KindUser: Small { type K: Kind; }
struct Core; impl BlockUser for Core { type Block = U64; } impl KindUser for Core { type K = Eager; }
struct Wrap<T, O>(T, O);
trait VarCore: KindUser + BlockUser {} impl VarCore for Core {}
impl<T: VarCore, O> BlockUser for Wrap<T, O> { type Block = T::Block; }
impl<T: VarCore, O: Size> KindUser for Wrap<T, O> where T::Block: Size { type K = T::K; }
trait Ser { type Z: Size; }
struct Sha;
impl Ser for Sha { type Z = SerSize<<Wrap<Core, U64> as BlockUser>::Block, <Wrap<Core, U64> as KindUser>::K>; }
fn main() { println!("{} {}", <Sha as Ser>::Z::S, <<Wrap<Core, U64> as KindUser>::K as Sealed>::N); }
