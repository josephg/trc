// A statement that a macro is given may be empty, also behind attributes.
#![allow(redundant_semicolons, unused_attributes)]
macro_rules! once { ($s:stmt) => { #[allow(unused)] $s; } }
macro_rules! more { ($($s:stmt)*) => { $(#[allow(unused)] $s;)* } }
macro_rules! through { ($s:stmt) => { once!($s); } }
fn main() {
    once!(;);
    more!(;);
    through!(;);
    once!(let a = 1);
    println!("done");
}
