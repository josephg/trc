// E0426: a macro does not see the labels at its call
macro_rules! m {
    () => { break 'a };
}
fn main() {
    'a: loop {
        m!();
    }
}
