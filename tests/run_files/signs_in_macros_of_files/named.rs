#[macro_export]
macro_rules! named {
    ($x:literal, ...) => { "dots" };
    ($x:ident <- $y:ident) => { "arrow" };
    ($a:tt) => { "one" };
    ($a:tt $b:tt) => { "two" };
    ($($t:tt)*) => { "more" };
}
pub fn calls() -> String { format!("{} {} {}", before!("b", ...), named!(a <- b), crate::by_path!(a <- b)) }
