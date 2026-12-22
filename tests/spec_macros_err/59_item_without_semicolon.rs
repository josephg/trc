// an item call in parentheses needs a `;`
macro_rules! m {
    () => { const X: i64 = 1; };
}
m!()
fn main() {
    let _x = X;
}
