extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
fn main() {
    let x = 1;
    macro_rules! m { () => { x } }
    let x = 2; out(x); out(m!());
    { let x = 3; out(m!() + x); macro_rules! m { () => { x * 100 } } out(m!()); let x = 9; out(m!() + x); }
    out(m!());
    macro_rules! outer { ($e:expr) => { { let x = $e; macro_rules! inn { () => { x + $e } } let x = 50; inn!() + x } } }
    out(outer!(7)); out(outer!(x));
    let f = |x: i32| { macro_rules! k { () => { x } } let x = 5; k!() + x }; out(f(1));
    for x in 0..2 { macro_rules! k { ($y:ident) => { let $y = x; } } k!(z); out(z); }
    'o: for i in 0..3 { macro_rules! brk { () => { break 'o } } for j in 0..3 { if i + j == 2 { brk!(); } out(i * 10 + j); } }
    let mut c = 0; macro_rules! inc { () => { c += 1; }; ($n:expr) => { c += $n; } } inc!(); inc!(5); inc! { 7 } out(c);
}
