// error: conflicting implementations of trait `Sweet`
trait Sugar {}
trait Sweet {}
impl<T: Sugar> Sweet for T {}
impl<U: Sugar> Sweet for Box<U> {}
fn main() {}
