trait Connection {
    fn all() -> impl Iterator<Item = Option<Self>>; //~ ERROR
}
trait Named {
    fn all(&self) -> impl Iterator<Item = Vec<Self>> //~ ERROR
    where
        Self: Send;
}
fn main() {}
