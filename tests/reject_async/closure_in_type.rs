//~ error: `Rc<u8>` cannot be sent
use std::{future::*, rc::Rc};
trait H { type O; }
struct C<F>(F);
impl<R, F: Fn(u8) -> R> H for C<F> { type O = R; }
struct E<T: H>(T, Option<T::O>);
fn sent<T: Send>(_: T) {}
fn main() { sent(async { let i = E(C(|x: u8| Rc::new(x)), None); ready(()).await; drop(i); }); }
