// Consts that need consts of files behind them, statics changed from several files, tables with references.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b;
const TOTAL: i64 = a::A + b::B;
fn main() {
    p(TOTAL); p(a::TABLE[1].len() as i64); p(b::ARR[2]);
    a::bump(); b::bump(); a::bump();
    unsafe { let n = a::COUNT; p(n); }
    p(b::S.f); p(a::SIZE as i64);
}
