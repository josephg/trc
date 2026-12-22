// E0599: a provided method uses what only a subtrait has
trait Tr {
    fn a(&self) -> i64 {
        self.b()
    }
}
trait Sub: Tr {
    fn b(&self) -> i64;
}
fn main() {}
