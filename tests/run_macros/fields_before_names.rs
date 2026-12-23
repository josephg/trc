// `$x.0.$f()`: the number is a field, not the start of a float. Also `$x.1.$n.$f()` with a number for `$n`.
#[derive(Clone, Copy)] struct N(u8, ((u8, u8), u8));
macro_rules! call { ($s:expr, $n:ident) => { $s.0.$n(1) } }
macro_rules! ops { ($($op:ident)*) => { impl N { $( fn $op(&mut self, o: u8) { self.0 = self.0.$op(o); } )* } } }
macro_rules! deep { ($s:expr, $f:tt, $o:ident) => { $s.1.$f.0.$o() } }
macro_rules! last { ($s:expr, $f:tt) => { $s.1.$f } }
macro_rules! two { ($d:tt) => { macro_rules! inner { ($d n:ident) => { (7u8, 2u8).0.$d n() } } } }
two!($);
ops!(wrapping_add wrapping_sub);
fn main() {
    let mut n = N(2, ((3, 4), 5)); n.wrapping_sub(4); println!("{}", n.0); n.wrapping_add(9); println!("{}", n.0);
    println!("{} {} {} {}", call!(n, wrapping_mul), deep!(n, 0, count_ones), last!(n, 1), inner!(count_ones));
    println!("{} {:?}", stringify!(x.0.y 0. 1.5), [1u8, 2, 3][0..1].len() as f32 * 1.5);
}
