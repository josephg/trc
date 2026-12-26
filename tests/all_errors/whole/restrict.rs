// A bound that is missing, for each way to write the others.
fn clone<T: Clone>(_: T) {}
fn free<T>(t: T) {
    clone(t);
}
fn bound<T: Send + Sync>(t: T) {
    clone(t);
}
fn behind<T, U>(_t: T, u: U)
where
    T: Send,
{
    clone(u);
}
struct Hold<T = u8>(T);
impl<T> Hold<T> {
    fn m(self) {
        clone(self.0);
    }
}
fn main() {}
