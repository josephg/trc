// What an own `Deref` gives of a value without a name that is no constant ends with the statement.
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
}
static S: N = N(1);
fn made() -> Holder<N> {
    Holder(&S)
}
fn main() {
    (*made()).told(); //~ ERROR temporary value dropped while borrowed
    (*Holder(&S)).told(); //~ ERROR temporary value dropped while borrowed
    made().told(); //~ ERROR temporary value dropped while borrowed
}
