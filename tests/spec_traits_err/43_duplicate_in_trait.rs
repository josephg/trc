// E0428: the trait has a method twice
trait Tr {
    fn a(&self) -> i64;
    fn a(&self) -> i64;
}
fn main() {}
