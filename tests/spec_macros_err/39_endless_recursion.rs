// a macro that calls itself for ever: the limit is 128
macro_rules! m {
    ($($a:tt)*) => { m!($($a)*) };
}
fn main() {
    m!(1);
}
