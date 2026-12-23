// `<_>::f()` with traits of which only one is in scope.
mod a { pub trait P { fn mk() -> Self; } impl P for u8 { fn mk() -> u8 { 1 } } impl P for u16 { fn mk() -> u16 { 2 } } } mod b { pub trait Q { fn mk() -> Self; } }
fn f<T: a::P>() -> T { use a::P; <_>::mk() }
fn main() { use a::P; let x: u16 = <_>::mk(); println!("{x} {}", f::<u8>()); let v: Vec<u8> = vec![<_>::mk(); 2]; println!("{v:?}"); }
