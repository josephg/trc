// What `concat!` in an attribute is given is looked at as in an expression.
#[doc = std::concat!("a" "b")] //~ ERROR expected token: `,`
fn main() {}
