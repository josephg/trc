// A macro of the prelude under another name, without a path.
use format_args as f;
use println as p;
mod m { use vec as v; pub fn g() -> Vec<i32> { v![1, 2] } }
fn main() {
    use stringify as s;
    p!("{} {} {:?}", f!("{}", 3), s!(a b), m::g());
    { use assert_eq as same; same!(m::g().len(), 2); }
}
