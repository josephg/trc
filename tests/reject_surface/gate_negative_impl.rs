struct S;
impl !Send for S {} //~ ERROR negative impls are experimental
fn main() {}
