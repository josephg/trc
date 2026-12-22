// E0391: traits that are supertraits of each other
trait A: B {}
trait B: A {}
fn main() {}
