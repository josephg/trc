// An own `Deref` is called on a constant, or on what is made of one: that is promoted, and what the call gives lasts for
// ever.
use std::ops::Deref;
struct Holder<T: 'static>(&'static T);
impl<T> Deref for Holder<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}
struct N(i32);
impl N {
    fn told(&'static self) {
        println!("{}", self.0);
    }
    fn itself(&self) -> &N {
        self
    }
}
struct Unit;
impl Deref for Unit {
    type Target = N;
    fn deref(&self) -> &N {
        &N(4)
    }
}
const ONE: N = N(1);
const HELD: Holder<N> = Holder(&N(2));
thread_local! { static LOCAL: N = const { N(5) }; }
fn main() {
    (*Holder(&ONE)).told();
    (*(Holder(&ONE))).itself().told();
    (*Holder(&N(3))).told();
    (*HELD).told();
    (*Unit).told();
    let r: &'static N = &*Unit;
    r.told();
    (*Holder(&LOCAL)).with(|n| println!("{}", n.0));
}
