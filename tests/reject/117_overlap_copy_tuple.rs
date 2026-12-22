trait K {}
impl<T: Copy> K for T {}
struct S;
impl K for (S, S) {}
fn main() {}
