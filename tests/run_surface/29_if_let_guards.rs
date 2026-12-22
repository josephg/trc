// `if let` in guards, also in chains, and when what they leave is dropped.
static mut LOG: u64 = 0;
struct D(u64); impl Drop for D { fn drop(&mut self) { unsafe { LOG = LOG * 10 + self.0; } } }
fn log() -> u64 { unsafe { std::mem::replace(&mut *(&raw mut LOG), 0) } }
fn some(n: u64) -> Option<D> { if n == 0 { None } else { Some(D(n)) } }
impl D { fn get(&self, n: u64) -> Option<D> { some(n) } fn is(&self, b: bool) -> bool { b } }
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn say(n: u64) { num(n); unsafe { putchar(10); } }
enum E { A(D, u64), B(D), C }
fn g(e: E, n: u64) -> u64 {
    match e {
        E::A(d, 1) if let Some(x) = d.get(n) && D(7).is(x.0 > 3) && let Some(y) = D(8).get(n - 1) => { let _l = D(9); x.0 + y.0 + d.0 }
        E::A(d, _) if n > 2 && let Some(x) = some(n - 1) => { x.0 * 10 + d.0 }
        E::B(D(k)) | E::A(D(k), _) if let Some(x) = some(n) && k > 1 => { k + x.0 }
        E::A(..) => 1, E::B(d) => 200 + d.0, E::C => 3,
    }
}
fn main() {
    for n in 0..8 { for k in 1..4 {
        say(g(E::A(D(k), 1), n)); say(log()); say(g(E::A(D(k), 2), n)); say(log()); say(g(E::B(D(k)), n)); say(log()); say(g(E::C, n));
    } }
}
