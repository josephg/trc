macro_rules! nothing { () => {} } macro_rules! id { ($($t:tt)*) => { $($t)* } } macro_rules! two { ($a:expr) => { id! { $a } nothing! {} } }
fn a() -> u8 { id! { 5 } nothing! {} } fn b() -> u8 { two! { 7 } } fn c(x: f32) -> f32 { two! { { let y = x; y + 1.0 } } }
macro_rules! cfg_if { ($(if #[cfg($meta:meta)] { $($tokens:tt)* }) else * else { $($tokens2:tt)* }) => { cfg_if! { @__items () ; $( ( ($meta) ($($tokens)*) ), )* ( () ($($tokens2)*) ), } };
 (@__items ($($not:meta,)*) ; ) => {};
 (@__items ($($not:meta,)*) ; ( ($($m:meta),*) ($($tokens:tt)*) ), $($rest:tt)*) => { #[cfg(all($($m,)* not(any($($not),*))))] cfg_if! { @__identity $($tokens)* } cfg_if! { @__items ($($not,)* $($m,)*) ; $($rest)* } };
 (@__identity $($tokens:tt)*) => { $($tokens)* }; }
struct F(f32); impl F { fn abs(self) -> f32 { cfg_if! { if #[cfg(foo)] { self.0.foo() } else { if self.0 < 0.0 { -self.0 } else { self.0 } } } }
 fn b(self) -> f32 { cfg_if! { if #[cfg(all())] { self.0 * 2.0 } else { nope } } } }
fn main() { println!("{} {} {} {} {}", a(), b(), c(1.5), F(-2.5).abs(), F(1.5).b()); }
