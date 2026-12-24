macro_rules! m { ($($t:tt)*) => { 0 $( + { let _ = stringify!($t); 1 } )* } }
fn main() { println!("{}", m!('céf32"a")); println!("{}", m!('cf32"a")); println!("{}", m!('é"a")); }
