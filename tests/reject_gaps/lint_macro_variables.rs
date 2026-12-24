#![deny(meta_variable_misuse)]
#![allow(unused_macros)]
macro_rules! ok {
    ($($a:ident = $($b:expr),*);* $(,)?) => { $( $(let $a = $b;)* )* };
    ($x:tt) => { macro_rules! inner { ($y:tt) => { $x + $y }; } };
}
macro_rules! bad {
    ($($a:ident),+) => { $(let $a = 1;)* }; //~ ERROR meta-variable repeats with different Kleene operator
    ($($a:ident);*) => { $a }; //~ ERROR variable `a` is still repeating at this depth
    ($a:ident) => { $b }; //~ ERROR unknown macro variable `b`
    () => { macro_rules! inner { ($x:tt $x:tt) => { $x }; } }; //~ ERROR duplicate matcher binding
    ($($a:ident)*, 1) => { $( macro_rules! $a { () => { $a }; } )* macro_rules! two { () => { $a }; } }; //~ ERROR variable `a` is still repeating at this depth
}
fn main() {}
