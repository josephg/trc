#![recursion_limit = "4"]
//! A method is found behind as many references as `recursion_limit` says.
struct S;
impl S { fn f(&self) {} }
fn main() {
    (&&&&S).f();
    (&&&&&S).f(); //~ ERROR reached the recursion limit while auto-dereferencing
}
