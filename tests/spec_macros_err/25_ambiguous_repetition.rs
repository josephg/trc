// an `ident` fits the repetition and what follows it
macro_rules! m {
    ($($a:ident)* $b:ident) => { 1 };
}
fn main() {
    let _x = m!(a b);
}
