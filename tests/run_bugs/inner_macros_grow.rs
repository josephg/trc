// flags: -g
// An expansion of a macro with `local_inner_macros` that outgrows its room, with lines for debuggers: the compiler crashed.
#[macro_export(local_inner_macros)]
macro_rules! double {
    ([] $($t:tt)*) => { count!($($t)*) };
    ([+ $($n:tt)*] $($t:tt)*) => { double!([$($n)*] $($t)* $($t)*) };
}
#[macro_export]
macro_rules! count { ($($t:tt)*) => { [$($t),*].iter().map(|x: &u32| *x as u64).sum::<u64>() } }

fn main() {
    println!("{}", double!([+ + + + + + + + + + + + + + +] 1 2 3));
}
