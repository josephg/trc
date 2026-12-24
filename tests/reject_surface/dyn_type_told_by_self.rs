trait Base { type Output; }
trait Helper: Base<Output = <Self as Helper>::Target> { type Target; }
fn f(_: &dyn Helper<Target = i32>) {} //~ ERROR
fn main() {}
