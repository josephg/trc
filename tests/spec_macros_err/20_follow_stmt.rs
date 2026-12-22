// `.` may not follow `stmt`
macro_rules! m {
    ($a:stmt .) => {};
}
fn main() {}
