extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! ops { ($a:tt $o:tt $b:tt) => { $a $o $b } }
macro_rules! kw { (let $n:ident be $v:expr) => { let $n = $v; }; (print $($e:expr),+) => { $(out($e);)+ }; (if $c:expr => $a:block otherwise $b:block) => { if $c $a else $b } }
macro_rules! punct { (<= $a:expr) => { $a }; (< $a:expr) => { 0 - $a }; (<< $a:expr) => { $a * 2 }; (.. $a:expr) => { 77 + $a }; (:: $a:expr) => { 5 }; (-> $a:expr) => { 6 }; (& $a:expr) => { 11 }; (&& $a:expr) => { 12 } }
fn main() { out(ops!(3 + 4)); out(ops!(3 << 4)); out(ops!((1 + 2) * 4)); kw!(let x be 5); kw!(print x, x + 1); out(kw!(if x == 5 => { 1 } otherwise { 2 })); out(punct!(<= 3)); out(punct!(< 3)); out(punct!(<< 3)); out(punct!(.. 3)); out(punct!(:: 3)); out(punct!(-> 3)); out(punct!(& 3)); out(punct!(&& 3)); }
