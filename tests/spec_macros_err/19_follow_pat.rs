// `|` may not follow `pat`
macro_rules! m {
    ($a:pat |) => {};
}
fn main() {}
