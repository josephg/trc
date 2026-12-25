trait O { type Ty<T: Copy>; type G<'a, T: 'a + Clone> where Self: 'a; }
impl O for () { type Ty<T: Copy> = T; type G<'a, T: 'a + Clone> = &'a T; }
struct W<T: Copy> { a: <() as O>::Ty<u8>, b: <() as O>::Ty<T>, c: Vec<<() as O>::Ty<&'static str>> }
struct N { a: <() as O>::Ty<P>, f: for<'a> fn(<() as O>::G<'a, P>) }
#[derive(Clone, Copy)] struct P;
fn f<X: O, T: Copy>(_: X::Ty<T>, _: <() as O>::Ty<P>, _: X::Ty<X::Ty<u8>>) where X::Ty<u8>: Copy {}
static S: <() as O>::Ty<u8> = 3;
trait Q: O { fn g<'a, T: Clone>(&'a self, x: Self::G<'a, T>) -> Self::Ty<u32>; }
impl Q for () { fn g<'a, T: Clone>(&'a self, _: Self::G<'a, T>) -> Self::Ty<u32> { S as u32 } }
fn main() { println!("{}", ().g(&P)); }
