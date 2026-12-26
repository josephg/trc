// edition: 2024
// What an `if let` and a `while let` find in a temporary of the condition does not outlive that.
struct Noisy<'a>(&'a u8);
impl Drop for Noisy<'_> {
    fn drop(&mut self) {}
}
impl Noisy<'_> {
    fn inner(&self) -> Option<Noisy<'_>> {
        Some(Noisy(self.0))
    }
}
fn branch(x: &u8) {
    let mut kept = None;
    if let Some(e) = Noisy(x).inner() { //~ ERROR
        kept = Some(e);
    }
    drop(kept);
}
fn main() {
    branch(&1);
}
