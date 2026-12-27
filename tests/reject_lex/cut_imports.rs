mod a {
pub fn f() {
}
use super::nothing;
}
use a::nowhere;
fn main() {
}
use a::f as nowhere;
