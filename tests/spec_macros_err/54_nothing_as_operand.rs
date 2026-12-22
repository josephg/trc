// an operand cannot be empty
macro_rules! m {
    () => {};
}
fn main() {
    let _x: () = m!();
}
