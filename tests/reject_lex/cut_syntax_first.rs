// The error of syntax is told first, wherever the file is cut: not that `m` is defined twice.
mod a {
#[macro_export]
macro_rules! m {
    () => {};
}
}
mod b {
#[macro_export]
macro_rules! m {
    () => {};
}
fn inner() {
}
}
fn main() {
}
fn e() {
    let = 1;
}
