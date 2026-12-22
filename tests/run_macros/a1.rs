extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
macro_rules! say { ($($e:expr),* $(,)?) => { $(num($e); ch(32);)* ch(10); }; }
macro_rules! add { ($a:expr, $b:expr) => { $a + $b }; }
macro_rules! max { ($x:expr) => ($x); ($x:expr, $($y:expr),+) => {{ let a = $x; let b = max!($($y),+); if a > b { a } else { b } }}; }
macro_rules! st { ($n:ident { $($f:ident : $t:ty),* }) => { struct $n { $($f: $t),* } impl $n { fn sum(&self) -> i32 { 0 $(+ self.$f as i32)* } } }; }
st!(P { x: i32, y: u8 });
macro_rules! swap { ($a:ident, $b:ident) => { let t = $a; $a = $b; $b = t; }; }
macro_rules! ty { () => { i32 }; ($t:ty) => { &$t }; }
macro_rules! pt { ($a:pat) => { ($a, _) }; }
macro_rules! def { ($n:ident, $v:expr) => { fn $n() -> i32 { let v = $v; v * 2 } }; }
def! { ten, 2 + 3 }
macro_rules! rep { ($($k:ident => [$($v:expr),*]);*) => { $( { let mut $k = 0; $( $k += $v; )* say!($k); } )* } }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
fn f(x: ty!()) -> ty!() { x + 1 }
fn main() {
    say!(1, 2, add!(3, 4) * 2);
    say!(max!(3, 9, 4));
    let p = P { x: 3, y: 4 };
    say!(p.sum());
    let mut a = 1; let mut b = 2;
    let t = 77;
    swap!(a, b);
    say!(a, b, t, ten(), f(2),);
    let pt!(q) = (5, 6);
    say!(q);
    rep!(a1 => [1, 2, 3]; b1 => []; c => [4]);
    macro_rules! loc { () => { t + a } }
    let t = 5;
    say!(loc!(), t);
    strs(stringify!(a + b (c, d) [ e ] { x: 1 } "s\n" 'a' 0x1f :: <T>));
    strs(concat!("x", 1, 2u8, 'c', true, -3, line!()));
    strs(module_path!());
    assert!(a == 2, "msg {}", a);
    assert_eq!(a, 2); assert_ne!(a, 3);
    say!(matches!(a, 1 | 2) as i32, matches!(a, x if x > 5) as i32);
    let r: ty!(i32) = &a;
    say!(*r, if cfg!(unix) { 1 } else { 0 });
}
