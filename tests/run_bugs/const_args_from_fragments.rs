// Constant arguments that are `$e:expr`, `$l:literal` or `$b:block` of a macro.
struct S<const N: usize>;
const fn lt<const A: usize, const B: usize>() -> bool { A < B }
trait T { fn n(&self) -> usize; } impl<const N: usize> T for S<N> { fn n(&self) -> usize { N } }
macro_rules! m { ($f:ident, $e:expr, $l:literal, $b:block) => { fn $f<const N: usize>() -> (bool, usize, bool, bool, usize) {
  type A = S<$e>; let x: S<$b> = S; (lt::<N, $e>(), S::<$e>.n() + A {}.n() + x.n(), lt::<$l, N>(), lt::<N, $b>(), <S<$l> as T>::n(&S)) } } }
m!(a, { u8::MAX as usize - 1 }, 3, { 2 + 2 });
macro_rules! p { ($b:block, $e:expr) => { fn p<const N: usize>() -> usize { S::<$b>.n() * 10 + S::<$e>.n() } } }
p!({ N }, { N });
fn main() { println!("{:?} {}", a::<5>(), p::<7>()); }
