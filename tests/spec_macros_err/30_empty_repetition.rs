// a repetition of nothing would never end
macro_rules! m {
    ($()*) => { 1 };
}
fn main() {}
