struct F<const A: usize>;
impl F<-1> {} //~ ERROR
fn main() {}
