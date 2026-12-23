// A macro of a body with a name that a call before it gives, while the file of a module waits in the arguments of another call.
macro_rules! fz_items { ($($i:item)*) => { $($i)* } }
extern "C" {
}
fn p(n: i64) { println!("{n}"); }
mod other;
macro_rules! limit { () => { }; }
macro_rules! define_reader { ($n:ident, $v:ident) => { macro_rules! $n { () => { $v }; } }; }
// The same with an item that others see.
macro_rules! define_items { ($n:ident) => { macro_rules! $n { ($t:ident) => { struct $t(i64); impl $t { fn get(&self) -> i64 { self.0 } } }; } }; }
// Here the name comes from outside.
macro_rules! level { ($d:tt $a:ident $b:ident) => { macro_rules! $a { ($d c:ident $d e:tt) => { macro_rules! $b { ($d e($d e t:tt)*) => { [$d c, $d e($d e t)*] }; } }; } }; }
level!($ make_pair_with pair);
fn main() {
    let x = 1;
    macro_rules! read_x { () => { }; }
    {
        define_reader!(read_inner, x);
        p(read_inner!() * 10 + x);
    }
    define_items!(cell);
    cell!(Cell);
    p(Cell(7).get() + other::fz1::from_file!(5));
    limit!(); read_x!();
    let first = 7;
    make_pair_with!(first $);
    p(pair!(3 * 3)[1]);
}
