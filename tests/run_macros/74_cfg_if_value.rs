// The value of a block comes from a macro at its end that makes statements, the last of which make nothing: `cfg_if!`.
macro_rules! cfg_if {
    ($(if #[cfg($meta:meta)] { $($tokens:tt)* }) else * else { $($tokens2:tt)* }) => { cfg_if! { @__items (); $( (($meta) ($($tokens)*)), )* (() ($($tokens2)*)), } };
    (@__items ($($not:meta,)*); ) => {};
    (@__items ($($not:meta,)*); (($($m:meta),*) ($($tokens:tt)*)), $($rest:tt)*) => { #[cfg(all($($m,)* not(any($($not),*))))] cfg_if! { @__identity $($tokens)* } cfg_if! { @__items ($($not,)* $($m,)*); $($rest)* } };
    (@__identity $($tokens:tt)*) => { $($tokens)* };
}
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn a(x: f32) -> f32 { cfg_if! { if #[cfg(nope)] { 1.0 } else { let y = x; y.abs() } } }
fn b(x: u8) -> D { let _e = D(x + 1); cfg_if! { if #[cfg(not(nope))] { println!("b"); D(x) } else if #[cfg(nope)] { 5 } else { 6 } } }
fn c(x: Option<u8>) -> Option<D> { cfg_if! { if #[cfg(nope)] { 1.0 } else { let d = D(x?); Some(d) } } }
fn unit() { cfg_if! { if #[cfg(nope)] { 1.0 } else { println!("unit"); } } }
fn early(x: bool) -> u8 { if x { return 3; } cfg_if! { if #[cfg(nope)] { 1.0 } else { return 4; } } }
macro_rules! none { () => {} } macro_rules! two { () => { none! {} none! {} } }
fn d() -> Vec<u8> { none! {} { println!("x"); } vec![1, 2] }
macro_rules! val { ($e:expr) => { $e } }
fn e() -> i64 { val! { 7 } none! {} two! {} }
fn f() -> i64 { let v: i64 = { val! { 7 } #[cfg(nope)] val! { 8 } two! {} }; v }
trait F { fn f(self) -> Self; } macro_rules! im { ($t:ty) => { impl F for $t { fn f(self) -> Self { cfg_if! { if #[cfg(nope)] { 1.0 } else { a(self as f32) as $t } } } } } } im!(f32); im!(f64);
fn main() { println!("{} {} {}", a(-1.0), (-2f32).f(), (-3f64).f()); println!("{}", b(1).0); println!("{} {}", c(Some(8)).is_some(), c(None).is_none()); unit(); println!("{} {} {:?} {} {}", early(true), early(false), d(), e(), f()); }
