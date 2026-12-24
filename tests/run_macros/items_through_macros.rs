// Macros whose calls make items only through others that are declared after them, and under other names.
use std::hint::black_box;

macro_rules! first { ($n:ident $v:expr) => { second!($n $v); }; }
macro_rules! second { ($n:ident $v:expr) => { third!($n $v); }; }
macro_rules! third { ($n:ident $v:expr) => { fn $n() -> i32 { black_box($v) } }; }
first!(top 1);

mod inner {
    macro_rules! make { ($n:ident) => { again!($n); }; }
    macro_rules! again { ($n:ident) => { pub struct $n; impl $n { pub fn get(&self) -> &'static str { stringify!($n) } } }; }
    make!(Made);
    pub(crate) use make as other;
    pub(crate) use again;
}
use inner::{again, other};
other!(Outside);

fn main() {
    first!(local 2);
    other!(Within);
    println!("{} {} {} {} {}", top(), local(), inner::Made.get(), Outside.get(), Within.get());
}
