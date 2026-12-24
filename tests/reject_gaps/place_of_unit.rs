// A value `()` that a block ends with is told where it is, one that `cfg` took away at the type of the fn.
fn unit() {}
fn last() -> i32 {
    unit() //~ ERROR
}
#[rustfmt::skip]
fn gone() -> i32 { //~ ERROR
    #[cfg(any())] { 1 }
}
async fn later() -> i32 {
    let _ = 1;
    unit() //~ ERROR
}
fn main() {}
