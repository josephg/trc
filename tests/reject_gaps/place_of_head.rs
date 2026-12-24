// A type that holds itself is told at its first word, behind its attributes.
#[allow(dead_code)]
pub //~ ERROR
struct List { next: Option<List> }
fn main() {}
