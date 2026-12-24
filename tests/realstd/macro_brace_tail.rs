// What a macro call with braces makes is an expression where it came as `$a:expr`, not statements. Found by macrofuzz.
macro_rules! twice { ($a:expr) => [if false { 24 } else { $a } * 2] }
macro_rules! last { ($a:expr) => { { let _ = 1; $a } } }
macro_rules! pass { ($a:expr) => { last!($a) } }
macro_rules! five { () => { 5 } }
macro_rules! less { ($a:expr) => { { $a -1 } } }
// With a `;` behind it the call is a statement, and may make several.
macro_rules! two { ($n:ident) => { let $n = 5; println!("{}", $n); } }
macro_rules! stmt { ($a:expr) => { $a; println!("end"); } }
macro_rules! hand { ($a:expr) => { stmt!($a); } }
fn main() {
    stmt! { two! {y} }
    stmt!(two!(y));
    hand! { two! {y} }

    println!("{} {} {}", last!(twice!{3}), twice!{twice!{3}}, pass!(twice!{3}));
    println!("{} {}", less!(five!{}), last!(std::convert::identity(twice!{3})));
}
