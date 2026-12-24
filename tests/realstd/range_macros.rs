// Bounds of ranges in patterns that are macros.
mod m { macro_rules! two { () => { 2 } } pub(crate) use two; }
macro_rules! lit { ($e:expr) => { $e } }
macro_rules! neg { () => { -5 } }
macro_rules! rng { ($a:expr, $b:expr, $v:expr) => { match $v { $a..=$b => 1, _ => 0 } } }
macro_rules! half { ($a:expr, $b:expr, $v:expr) => { match $v { $a..$b => 1, _ => 0 } } }
macro_rules! from { ($a:expr, $v:expr) => { match $v { $a.. => 1, _ => 0 } } }
macro_rules! to { ($a:expr, $v:expr) => { match $v { ..=$a => 1, _ => 0 } } }
macro_rules! some { ($a:expr, $b:expr, $v:expr) => { match $v { Some($a..=$b) | Some(100) => 1, Some(_) => 2, None => 0 } } }
macro_rules! one { ($a:expr, $v:expr) => { match $v { $a => 1, _ => 0 } } }
macro_rules! refd { ($a:expr, $b:expr, $v:expr) => { $v.iter().filter(|x| matches!(x, $a..=$b)).count() } }
fn main() {
    let l = [-6i32, -5, 0, 1, 2, 3, 7, 8, 9];
    for v in l {
        print!("{}{}{}", rng!(lit!(1), lit!(7), v), rng!(m::two!(), 7, v), rng!(neg!(), m::two!(), v));
        print!("{}{}", half!(lit!(1), lit!(7), v), half!(1, crate::m::two!(), v));
        print!("{}{}{}", from!(m::two!(), v), to!(lit!(3), v), one!(lit!(3), v));
        println!("{}{}", some!(lit!(1), lit!(7), Some(v)), some!(lit!(lit!(1)), m::two!(), None::<i32>));
    }
    println!("{} {}", refd!(lit!(1), lit!(7), l), refd!(neg!(), m::two!(), l));
    println!("{}{}", rng!(lit!('a'), lit!('f'), 'c'), rng!(lit!('a'), lit!('f'), 'z'));
    println!("{}{}{}{}", rng!(k::C, 9, 5), rng!(1, k::C, 4), from!(k::C, 4), some!(k::C, lit!(k::D), Some(7)));
}
mod k { pub const C: i32 = 3; pub const D: i32 = 7; }
