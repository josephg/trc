// E0308: a provided method is checked although no impl exists
trait Tr {
    fn a(&self) -> i64 {
        true
    }
}
fn main() {}
