#[derive(PartialEq, Eq, Ord)]
struct A<T>(T);
impl<T: PartialOrd + Clone> PartialOrd for A<T> { fn partial_cmp(&self, _: &Self) -> Option<std::cmp::Ordering> { None } }
fn main() {}
