#[macro_export]
macro_rules! by_path {
    ($x:literal, ...) => { "dots" };
    ($x:ident <- $y:ident) => { "arrow" };
    ($a:tt) => { "one" };
    ($a:tt $b:tt) => { "two" };
    ($($t:tt)*) => { "more" };
}
pub fn calls() -> String { format!("{} {}", before!(...), crate::named!(<-)) }
