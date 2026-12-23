// Literals with suffixes are one token to a macro, whatever comes right behind.
extern "C" { fn putchar(c: i32) -> i32; }
fn n(x: i64) { if x > 9 { n(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
fn nl(x: i64) { n(x); unsafe { putchar(10); } }
macro_rules! count { ($($t:tt)*) => { [$(stringify!($t)),*].len() } }
macro_rules! first { ($a:tt $($t:tt)*) => { stringify!($a).len() } }
macro_rules! lit { ($a:literal $b:literal) => { stringify!($a $b).len() } }
macro_rules! rest { ($a:tt, $($t:tt)*) => { $($t)* } }
macro_rules! is { ("a") => { 3 }; ($t:tt) => { 4 } }
macro_rules! cfg_if { ($(if #[cfg($m:meta)] { $($t:tt)* } else)* { $($u:tt)* }) => { $( #[cfg($m)] cfg_if!{@ $($t)*} )* cfg_if!{@ $($u)*} }; (@ $($t:tt)*) => { $($t)* } }
cfg_if! { if #[cfg(nope)] { compile_error!("a \
  `b = "avx512"` c"); } else { type T = u8; } }
fn main() {
    let l = [count!("a"b"c"), count!("a"b'c'), count!("a"b#x), count!('a'b'c'), count!("a"r#"c"#), count!(b"a"bc"c"d), count!(1u"c"), count!("a"b), first!("a"b"c"), first!('x'yz'c'), lit!("a"b"c"d),
        rest!("a"b, 7), is!("a"b), is!("a"c), is!("a"), is!("b"b), count!(c"a"c"b"), count!("a"é"b")];
    for x in l { nl(x as i64); }
    let _: T = 1;
}
