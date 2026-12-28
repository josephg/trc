macro_rules! before {
    ($x:literal, ...) => { "dots" };
    ($x:ident <- $y:ident) => { "arrow" };
    ($a:tt) => { "one" };
    ($a:tt $b:tt) => { "two" };
    ($($t:tt)*) => { "more" };
}
macro_rules! make {
    ($name:ident, $d:tt) => {
        macro_rules! $name {
            ($d x:literal, ...) => { "dots" };
            ($d x:ident <- $d y:ident) => { "arrow" };
            ($d ($d t:tt)*) => { [$d (stringify!($d t)),*].len() };
        }
    };
}
