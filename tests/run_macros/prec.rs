extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! mul { ($a:expr, $b:expr) => { $a * $b } }
macro_rules! neg { ($a:expr) => { -$a } }
macro_rules! id { ($a:expr) => { $a } }
macro_rules! cmp { ($a:expr, $b:expr) => { $a == $b } }
macro_rules! cast { ($a:expr, $t:ty) => { $a as $t } }
macro_rules! meth { ($a:expr) => { $a.wrapping_add(1) } }
macro_rules! sub { ($a:expr) => { 10 - $a - $a } }
macro_rules! rng { ($a:expr, $b:expr) => { for i in $a..$b { out(i); } } }
macro_rules! iff { ($a:expr) => { if $a { 1 } else { 0 } } }
macro_rules! idx { ($a:expr, $i:expr) => { $a[$i] } }
macro_rules! nested { ($a:expr) => { mul!($a, $a + 1) } }
struct S { a: i32 }
fn main() {
    out(mul!(1 + 2, 3 + 4)); out(neg!(1 + 2)); out(id!(1 + 2) * 3); out(cmp!(1 + 1, 2) as i32);
    out(cast!(300 + 1, u8) as i32); out(meth!(-5i32)); out(meth!(2i32 + 3)); out(sub!(3 - 1)); rng!(1 + 1, 2 * 2 + 1);
    out(iff!(S { a: 1 }.a == 1)); out(iff!(1 < 2 && 2 > 1 || false)); out(idx!([1, 2, 3], 1 + 1)); out(nested!(2 + 1));
    let x = 5; out(mul!(if x > 3 { 2 } else { 3 }, 4)); out(id!({ 3 }) + 1); out(-id!(3) + 1); out(mul!(x as i32, 2));
    let v = &mut 3; *v += id!(2 + 2) * 2; out(*v); out(!id!(1 | 2) & 7);
    out(id!(1 + 2) - id!(3 - 4)); let c = id!(|a: i32| a + 1); out(c(2)); out(id!(|a: i32| a * 2)(4));
    let r = id!(x); out(r); let mut y = 1; id!(y) = 9; out(y); id!(y) += 1; out(y); id!(y = 3); out(y);
}
