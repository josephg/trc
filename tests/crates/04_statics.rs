//@ a.rs
pub static mut COUNT: i64 = 40;
static HIDDEN: [i64; 4] = [1, 2, 3, 4];
pub static WORDS: [&str; 3] = ["ab", "cde", "f"];
pub static FNS: [fn(i64) -> i64; 2] = [one, two];
fn one(x: i64) -> i64 { x + 1 }
fn two(x: i64) -> i64 { x + 2 }
pub static mut BIG: [u8; 100000] = [0; 100000];
pub static mut SMALL: [u8; 3] = [0; 3];
pub static REF: &i64 = &LIST[0];
pub static mut CELL: Cell = Cell { p: &[1, 2, 3, 4], n: 5 };
pub struct Cell { pub p: &'static [i64; 4], pub n: i64 }
pub const LIST: &[i64] = &[10, 20, 30];
pub const S: &str = "const";
pub const F: fn(i64) -> i64 = two;
pub const MAX: usize = 2 + 2;
pub const ARR: [u8; MAX] = [7; MAX];
pub fn next() -> i64 { unsafe { COUNT += 1; COUNT } }
pub fn gen<T>(_: T) -> i64 { unsafe { COUNT += 10; COUNT + HIDDEN[1] } }
pub trait T { const C: i64; const D: i64 = Self::C * 2; const L: &'static [i64]; }
impl T for u8 { const C: i64 = 3; const L: &'static [i64] = &[1, 2]; }
//@ b.rs: a
pub static mut MINE: i64 = 0;
pub fn step() -> i64 { unsafe { MINE += a::next(); MINE } }
pub static ALIAS: &[i64] = a::LIST;
pub const TWICE: usize = a::MAX * 2;
//@ main.rs: a b io
use a::T;
static LOCAL: &str = a::S;
static CALL: fn(i64) -> i64 = a::F;
struct Mine; impl T for Mine { const C: i64 = b::TWICE as i64; const L: &'static [i64] = a::LIST; }
fn main() { unsafe {
    io::n(a::next()); io::n(b::step()); a::COUNT = 100; io::n(b::step()); io::n(a::gen(1u8)); io::n(a::gen("x")); io::n(a::COUNT);
    let mut i = 0; while i < 3 { io::s(a::WORDS[i]); i += 1; } io::n(a::FNS[0](5)); io::n(a::FNS[1](5));
    a::BIG[99999] = 4; a::BIG[5] += 1; a::SMALL[1] = 9; io::n(a::BIG[99999] as i64 + a::BIG[5] as i64 + a::SMALL[1] as i64);
    io::n(*a::REF); io::n(a::CELL.p[3]); a::CELL.n += 1; io::n(a::CELL.n); a::CELL.p = &[9, 8, 7, 6]; io::n(a::CELL.p[3]);
    io::n(a::LIST[2]); io::n(a::ARR[3] as i64); io::s(LOCAL); io::n(CALL(1)); io::n(b::ALIAS[1]);
    io::n(u8::D); io::n(<u8 as T>::L.len() as i64); io::n(Mine::D); io::n(Mine::L[0]);
} }
//@ expected
41
42
143
113
123
121
abcdef6
7
14
10
4
6
6
30
7
const3
20
6
2
16
10
