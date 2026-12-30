// The type parameters of a trait have a size in its constants, also behind a const parameter.
pub enum Either<L, R, C> { Left([L; 0], C), Right([R; 0], C) }
trait If<const B: bool, T, F> { type Chosen; const PROOF: Option<Either<T, F, Self::Chosen>>; }
impl<T, F> If<true, T, F> for () { type Chosen = T; const PROOF: Option<Either<T, F, T>> = None; }
trait Seq<const N: usize, T>: Sized { const S: [T; N]; }
impl Seq<2, u8> for u8 { const S: [u8; 2] = [1, 2]; }
fn main() { println!("{} {:?}", <() as If<true, u8, u16>>::PROOF.is_none(), <u8 as Seq<2, u8>>::S); }
