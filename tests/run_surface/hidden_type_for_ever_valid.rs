
pub trait Co: Send + 'static { type Out; fn ap(self, w: &mut u8) -> Self::Out; } impl<F, O> Co for F where F: FnOnce(&mut u8) -> O + Send + 'static { type Out = O; fn ap(self, w: &mut u8) -> O { self(w) } } pub trait Qf {} pub fn da<F: Qf>() -> impl Co<Out = ()> { |w: &mut u8| {} } pub fn qu(c: impl Co<Out = ()>) {} pub trait Pl { fn x(self); } pub fn pl<F: Qf>() -> impl Pl { M } pub struct M; impl Pl for M { fn x(self) {} } pub fn st<T: 'static>(t: T) {}
fn a<F: Qf>() { qu(da::<F>()) }
fn c<F: Qf>() { st(da::<F>()) }
fn d<F: Qf>() -> Box<dyn Co<Out = ()>> { Box::new(da::<F>()) }
fn e<F: Qf>() -> Box<dyn std::any::Any> { Box::new(da::<F>()) }
fn main() {}
