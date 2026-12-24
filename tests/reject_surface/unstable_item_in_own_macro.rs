macro_rules! step { () => { std::iter::Step::forward(1, 2) } } //~ ERROR
fn main() { let _: i32 = step!(); }
