// A supertrait of a supertrait that names an associated type of a parameter, as `Http2ServerConnExec` of hyper.
pub trait Body { type Data; }
mod up { pub trait Up<D> { fn x(&self) where D: Sized {} } impl<D, T> Up<D> for T {} }
mod sealed { pub trait Sealed<T> {} impl<T, E> Sealed<T> for E {} }
pub trait Exec<F, B: Body>: up::Up<B::Data> + sealed::Sealed<(F, B)> + Clone {}
impl<E: Clone, F, B: Body> Exec<F, B> for E where E: up::Up<B::Data> {}
pub trait Srv<A, B: Body>: Exec<A, B> {}
impl<A, B: Body, T: Exec<A, B>> Srv<A, B> for T {}
struct S; impl Body for S { type Data = u16; } fn f<T: Srv<u8, S>>(t: T) -> T { t.clone() } fn main() { println!("{}", f(5u64)); }
