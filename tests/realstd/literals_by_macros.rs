// Patterns that are calls of macros, matched as expressions by one or several other macros: fine if a literal comes out.
macro_rules! neg { ($l:literal) => { -$l }; }
macro_rules! lit { ($l:literal) => { $l }; }
macro_rules! tt { ($($t:tt)*) => { $($t)* }; }
macro_rules! ex { ($t:expr) => { $t }; }
macro_rules! ex2 { ($t:expr) => { ex!($t) }; }
macro_rules! ex3 { ($t:expr) => { ex2!($t) }; }
macro_rules! some { ($t:expr) => { Some(ex2!($t)) }; }
fn main() {
    println!("{}", match -5 { ex2!(neg!(5)) => 1, _ => 2 });
    println!("{}", match -5 { ex2!(-5) => 1, _ => 2 });
    println!("{}", match 5 { ex3!(tt!(lit!(4))) | ex3!(tt!(lit!(5))) => 1, _ => 2 });
    println!("{}", match "ab" { ex2!(concat!("a", "b")) => 1, _ => 2 });
    println!("{}", match Some("N") { some!(stringify!(N)) => 1, _ => 2 });
    println!("{}", match true { ex2!(lit!(true)) => 1, ex2!(lit!(false)) => 2 });
    println!("{}", if let ex2!(lit!(b'x')) = b'y' { 1 } else { 2 });
}
