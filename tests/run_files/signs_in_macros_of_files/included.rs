macro_rules! included {
    ($x:literal, ...) => { "dots" };
    ($x:ident <- $y:ident) => { "arrow" };
    ($a:tt) => { "one" };
    ($a:tt $b:tt) => { "two" };
    ($($t:tt)*) => { "more" };
}
