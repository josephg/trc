// A parameter in front of the first local type, by itself or by an alias, and an associated type if no local type is there.
trait Other { type Out; }
trait Same { type Output; }
impl<T> Same for T { type Output = T; }
struct Local<T>(T);
type Itself<T> = T;
impl<T> PartialEq<Local<T>> for T { fn eq(&self, _: &Local<T>) -> bool { true } } //~ ERROR
impl<T> PartialOrd<Local<T>> for Itself<T> { fn partial_cmp(&self, _: &Local<T>) -> Option<std::cmp::Ordering> { None } } //~ ERROR
impl<T: Same> std::ops::Add<Vec<T>> for <T as Same>::Output { type Output = T; fn add(self, _: Vec<T>) -> T { loop {} } } //~ ERROR
impl<T> std::ops::Sub<Local<T>> for Box<T> { type Output = T; fn sub(self, _: Local<T>) -> T { loop {} } } //~ ERROR
fn main() {}
