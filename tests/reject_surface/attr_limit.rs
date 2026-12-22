#![recursion_limit = "10"] macro_rules! m { () => { 0 }; ($a:tt $($b:tt)*) => { 1 + m!($($b)*) } } fn main() { let _x = m!(a b c d e f g h i j k l m n); }
