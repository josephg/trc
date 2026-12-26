// E0621
use std::sync::Mutex;
use std::ops::*;
struct Cut { b: u32 }
struct Fs { late: Mutex<Vec<&'static Cut>> }
trait Yo<'a>: 'static { type Out: 'a; }
trait Mk { type Da: for<'a> Yo<'a>; }
trait Ne { type Lo: 'static + for<'a> Yo<'a, Out = Self::Lb<'a>>; type Lb<'a>; type Ml: Mk<Da = Self::Lo>; fn id<'a>(s: &'a <Self::Lo as Yo<'a>>::Out) -> &'a Self::Lb<'a>; }
struct Pay<M: Mk>(M::Da);
impl<M: Mk> Pay<M> { fn get<'a>(&'a self) -> &'a <M::Da as Yo<'a>>::Out { loop {} } }
struct Er<D>(D);
impl<D: for<'a> Yo<'a>> Mk for Er<D> { type Da = D; }
fn e<'a>(v: &'a str, w: &str, p: &dyn Fn(&str) -> &str) -> &'a str { p(v); p(w) } //~ ERROR
fn main() {}
