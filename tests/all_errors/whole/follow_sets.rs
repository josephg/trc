macro_rules! a { ($x:expr $y:expr) => {} }
macro_rules! b { ($x:expr + $y:ty) => {} }
macro_rules! c { ($($x:expr)*) => {} }
macro_rules! d { ($x:pat | $y:ty) => {} }
macro_rules! e { ($x:ty + 1) => {} }
macro_rules! f { ($x:expr $(, $y:expr)* ; $z:stmt + 1) => {} }
macro_rules! g { ($x:path [1]) => {} }
macro_rules! h { ($x:vis) => {} }
macro_rules! i { ($x:pat_param in $y:expr) => {} }
macro_rules! j { ($x:ty $(+)? ) => {} }
macro_rules! k { ($x:expr ; $y:expr => (a b)) => {} }
macro_rules! l { ($x:block $y:ident) => {} }
fn main() {}
