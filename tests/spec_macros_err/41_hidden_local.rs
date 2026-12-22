// E0425: a local of the macro is not visible to the caller
macro_rules! m {
    ($e:expr) => {{
        let x = 1;
        x + $e
    }};
}
fn main() {
    let _y: i64 = m!(x);
}
