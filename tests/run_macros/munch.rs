extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! cnt { () => { 0 }; ($h:tt $($t:tt)*) => { 1 + cnt!($($t)*) } }
macro_rules! calc { (eval $e:expr) => { out($e) }; (eval $e:expr, $(eval $es:expr),+) => { { calc! { eval $e } calc! { $(eval $es),+ } } } }
macro_rules! rev { ([] $($r:tt)*) => { [$($r),*] }; ([$h:tt $($t:tt)*] $($r:tt)*) => { rev!([$($t)*] $h $($r)*) } }
macro_rules! cb { ($cb:ident ! ($($a:tt)*)) => { $cb!($($a)* 9) } }
macro_rules! show { ($($x:tt)*) => { $(out($x);)* } }
macro_rules! opt { ($a:expr $(, $b:expr)? $(; $c:ident)*) => { $a $(+ $b)? $(+ $c)* } }
macro_rules! mat { ($([$($x:expr),*]),*) => { [$([$($x),*]),*] } }
macro_rules! cross { ($($a:ident)*; $($b:expr),*) => { $( let $a = [$($b),*]; )* } }
macro_rules! cross2 { ($($a:ident)*; $b:tt) => { $( let $a = $b; )* } }
macro_rules! sepd { ($($a:expr);* $(;)?) => { 0 $(+ $a)* } }
macro_rules! arrow { ($($a:ident => $b:expr),+ $(,)?) => { $(let $a = $b;)+ } }
fn main() {
    out(cnt!(a b (c d) e , ;)); calc!(eval 1 + 2, eval 3 * 4, eval 5); let r = rev!([1 2 3 (4 + 1)]); out(r[0] * 1000 + r[1] * 100 + r[2] * 10 + r[3]);
    cb!(show!(1 2 3)); let z = 5; let w = 6; out(opt!(1)); out(opt!(1, 2)); out(opt!(1, 2; z; w)); out(opt!(1; z));
    let m = mat!([1, 2], [3, 4]); out(m[1][0]); cross2!(a b; [1, 2]); out(a[0] + b[1]); out(sepd!(1; 2; 3;)); out(sepd!(1; 2)); arrow!(p => 1, q => p + 1,); out(p + q);
}
