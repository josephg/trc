// so does a definition in parentheses
macro_rules! m (
    () => { 1 };
)
fn main() {
    m!();
}
