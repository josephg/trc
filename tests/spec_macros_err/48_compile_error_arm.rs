// compile_error! in the arm that is taken
macro_rules! m {
    (good) => { 1 };
    ($($t:tt)*) => { compile_error!("only `good` is allowed") };
}
fn main() {
    let _x = m!(good);
    let _y: i32 = m!(bad);
}
