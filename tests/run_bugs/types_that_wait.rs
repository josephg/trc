// What traits say of associated types names one that is told by a bound whose turn has not come yet (fearless_simd).
trait Num { type M: Num<M = Self::M>; }
trait IntNum: Num { type Native<S: All>: Int<S>; type Other: IntNum<M = Self::M, Other = Self::Other>; }
trait Vect<S: All>: Copy { type E: Num; type M: Mask<S, E = <Self::E as Num>::M>; type Block: Vect<S, E = Self::E, Block = Self::Block>; const LEN: usize; }
trait Int<S: All>: Vect<S, E: IntNum> { type U: Int<S>; }
trait Mask<S: All> { type E: IntNum<M = Self::E>; type Ints: Int<S, E = Self::E, M = Self>; }
trait MWide<S: All>: Mask<S> { type W: MNarrow<S, N = Self>; }
trait MNarrow<S: All>: Mask<S> { type N: MWide<S, W = Self>; }
trait Wide<S: All>: Vect<S, M: MWide<S, W = <Self::W as Vect<S>>::M>> { type W: Narrow<S, N = Self>; }
trait Narrow<S: All>: Vect<S, M: MNarrow<S, N = <Self::N as Vect<S>>::M>> { type N: Wide<S, W = Self>; }
trait IntWide<S: All>: Int<S> + Wide<S, W: Int<S>> {}
trait All: Copy {
    type A: Int<Self, M = Self::MA> + IntWide<Self, W = Self::B>;
    type B: Int<Self, M = Self::MB> + Narrow<Self, N = Self::A> + IntWide<Self, W = Self::C>;
    type C: Int<Self, M = Self::MC> + Narrow<Self, N = Self::B>;
    type MA: Mask<Self, E = i8, Ints = Self::A> + MWide<Self, W = Self::MB>;
    type MB: Mask<Self, E = i16, Ints = Self::B> + MNarrow<Self, N = Self::MA> + MWide<Self, W = Self::MC>;
    type MC: Mask<Self, E = i32, Ints = Self::C> + MNarrow<Self, N = Self::MB>;
}
impl Num for i8 { type M = Self; }
impl Num for i16 { type M = Self; }
impl Num for i32 { type M = Self; }
impl IntNum for i8 { type Native<S: All> = S::A; type Other = Self; }
impl IntNum for i16 { type Native<S: All> = S::B; type Other = Self; }
impl IntNum for i32 { type Native<S: All> = S::C; type Other = Self; }
#[derive(Clone, Copy)]
struct One;
#[derive(Clone, Copy)]
struct V<const N: usize>;
struct M<const N: usize>;
macro_rules! vects { ($($n:literal $e:ident,)*) => { $(
    impl Vect<One> for V<$n> { type E = $e; type M = M<$n>; type Block = Self; const LEN: usize = $n; }
    impl Int<One> for V<$n> { type U = Self; }
    impl Mask<One> for M<$n> { type E = $e; type Ints = V<$n>; }
)* } }
vects! { 16 i8, 8 i16, 4 i32, }
macro_rules! wide { ($($n:literal $m:literal,)*) => { $(
    impl MWide<One> for M<$n> { type W = M<$m>; }
    impl MNarrow<One> for M<$m> { type N = M<$n>; }
    impl Wide<One> for V<$n> { type W = V<$m>; }
    impl Narrow<One> for V<$m> { type N = V<$n>; }
    impl IntWide<One> for V<$n> {}
)* } }
wide! { 16 8, 8 4, }
impl All for One { type A = V<16>; type B = V<8>; type C = V<4>; type MA = M<16>; type MB = M<8>; type MC = M<4>; }
fn len<S: All, T: IntNum>() -> usize { <T::Native<S> as Vect<S>>::LEN }
fn wider<S: All>() -> usize { <<S::A as Wide<S>>::W as Vect<S>>::LEN }
fn main() { println!("{} {} {} {}", len::<One, i8>(), len::<One, i16>(), len::<One, i32>(), wider::<One>()); }
