// E0277: a struct with a bound is named with an argument that does not meet it
trait Tr {}
struct W<T: Tr>(T);
struct S;
fn f(w: &W<S>) {}
fn main() {}
