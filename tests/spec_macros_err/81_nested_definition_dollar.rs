// an inner macro cannot have repetitions of its own without a `$` from outside
macro_rules! outer {
    ($n:ident) => {
        macro_rules! $n {
            ($($a:expr),*) => { 0 $(+ $a)* };
        }
    };
}
outer!(sum);
fn main() {
    let _x = sum!(1, 2);
}
