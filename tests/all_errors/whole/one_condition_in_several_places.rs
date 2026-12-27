// A condition that fails is told once for a type or the head of a fn, but under `derive` for each field.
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

struct Plain;
#[derive(Hash)]
struct Derived {
    first: Plain,
    second: Plain,
}

trait Get {
    type Value: ?Sized;
    fn get(&self) -> Self::Value
    where
        Self::Value: Sized;
}

fn main() {}
