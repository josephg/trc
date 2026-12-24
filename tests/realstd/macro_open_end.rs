// Expressions that would take in what is behind them, given to a macro: they end where they were written to end.
macro_rules! each { ($e:expr) => { for i in $e { print!("{i} "); if i > 6 { break; } } } }
macro_rules! each2 { ($e:expr) => { each!($e) } }
macro_rules! when { ($e:expr) => { if $e { println!("yes") } } }
macro_rules! of { ($e:expr) => { match $e { _ => println!("some") } } }
macro_rules! at { ($v:expr, $r:expr) => { println!("{:?} {:?}", &$v[$r], ($r,)) } }
macro_rules! rest { ($p:pat) => { let [a, b @ $p] = [1, 2, 3]; println!("{a} {b:?}"); let ($p, c) = (4, 5); println!("{c}") } }
macro_rules! stmt { ($e:expr) => { $e; }; (@ $e:expr) => { $e } }
fn a() { println!("a"); when!(return); println!("not here"); }
fn b() { println!("b"); of!(return); println!("not here"); }
fn c() { println!("c"); stmt!(return); }
fn d() -> i32 { loop { stmt!(@ break) } 3 }
fn main() {
    let n = 4;
    each!(5..); each2!(6..); each2!(n + 1..); each!(1..3); println!();
    of!(0..); of!(..); at!([1, 2], ..); at!([1, 2], 1..); rest!(..);
    a(); b(); c(); println!("{}", d());
    loop { when!(break); }
    'a: loop { loop { when!(break 'a); } }
    let mut k = 0; 'c: while k < 2 { k += 1; loop { stmt!(continue 'c); } }
}
