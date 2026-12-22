// `cfg_select!` as items, statements, expression, type and pattern; hygiene.
unsafe extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: i32) { unsafe { if n >= 10 { putchar(48 + n / 10 % 10); } putchar(48 + n % 10); putchar(10); } }
cfg_select! {
    windows => { fn os() -> i32 { 1 } }
    any(unix, target_family = "wasm") => { fn os() -> i32 { 2 } fn more() -> i32 { 1 } }
    _ => { compile_error!("not here"); }
}
struct S;
impl S { cfg_select! { not(all()) => {} _ => { const N: i32 = 5; fn f(&self) -> i32 { Self::N } } } }
type T = cfg_select! { windows => i64, _ => { i32 } };
macro_rules! m { ($x:expr, $n:ident) => { cfg_select! { windows => { compile_error!("x") } _ => {{ let $n = $x * 2; let hidden = 1; $n + hidden }} } } }
macro_rules! c { ($e:expr, $n:ident) => { cfg_select! { $e => { fn $n() -> i32 { 1 } } _ => { fn $n() -> i32 { 0 } } } } }
c!(true, c1);
c!(not(any(true, unix)), c2);
c!(panic = "abort", c3);
fn main() {
    let hidden = 40;
    cfg_select! { false => { let y = 1; } true => { let y = 2; let z = y + 1; } }
    p(os()); p(more()); p(S.f());
    let a = cfg_select! { windows => 1, true => if y == 2 { 7 } else { 8 } _ => 9 } + 1;
    p(y); p(z); p(a);
    let b: T = { m!(1 + 2, k) };
    p(b); p(hidden); p(c1()); p(c2()); p(c3());
    p(match 3 { cfg_select! { unix => { 3 | 4 } _ => 3 } => 1, _ => 0 });
}
