// A condition that fails is told once for a type or the head of a fn.
#![allow(unused_variables)]
struct Wrapper<T: Copy>(T);
struct Twice {
    first: Wrapper<String>,
    second: Wrapper<String>,
}
enum Either {
    Left(Wrapper<String>),
    Right(Wrapper<String>),
}
fn head(first: Wrapper<String>, second: Wrapper<String>) {}

trait Get {
    type Value: ?Sized;
    fn get(&self) -> Self::Value
    where
        Self::Value: Sized;
}

fn main() {}
