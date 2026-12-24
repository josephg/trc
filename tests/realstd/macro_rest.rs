// `..` and `x @ ..` in patterns that macros make. Found by cratefuzz.
macro_rules! rest { () => { .. } }
macro_rules! rest2 { () => { rest!() } }
macro_rules! by_path { () => { crate::rest!() } }
use rest;
macro_rules! tokens { ($($t:tt)*) => { $($t)* } }
macro_rules! pat { ($p:pat) => { $p } }
struct T(i32, i32, i32);
fn f((a, rest!()): (i32, i32, i32)) -> i32 { a }
fn main() {
    let T(a, rest!()) = T(1, 2, 3); let T(rest2!(), c) = T(1, 2, 3); println!("{a} {c}");
    let (a, tokens!(..)) = (1, 2, 3); let [pat!(..), c] = [4, 5, 6]; println!("{a} {c}");
    let (rest!(),) = (1, 2); let (crate::rest!(), e) = (1, 2); let [a, by_path!()] = [e, 1, 2]; println!("{a}"); let (a, rest!(), d) = (1, 2, 3, 4); println!("{a} {d}");
    for l in [&[1, 2, 3][..], &[4], &[]] {
        match l { [a, tokens!(b @ ..), c] => println!("{a} {b:?} {c}"), [x, rest!()] => println!("{x}"), [rest2!()] => println!("none") }
        match l { [a, pat!(b @ ..)] => println!("{a} {b:?}"), [tokens!(..)] => println!("none") }
    }
    println!("{} {}", f((1, 2, 3)), (|(rest!(), b): (i32, i32, i32)| b)((1, 2, 3)));
}
