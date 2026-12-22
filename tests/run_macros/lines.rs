extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! l { () => { line!() } }
macro_rules! l2 { ($e:expr) => { ($e, line!(), l!(), column!()) } }
fn main() {
    out(line!() as i32); out(column!() as i32);
    out(l!() as i32);
    let a = l2!(
        line!()
    ); out(a.0 as i32); out(a.1 as i32); out(a.2 as i32); out(a.3 as i32);
    strs(file!().len_ok());
}
trait Lo { fn len_ok(&self) -> &str; }
impl Lo for str { fn len_ok(&self) -> &str { self } }
