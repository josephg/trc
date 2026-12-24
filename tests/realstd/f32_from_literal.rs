// A literal that becomes an `f32` by `From` or `Into` is one, although `f16` could, too.
fn convert(x: impl Into<f32>) -> f32 { x.into() }
fn from<T>(x: T) -> f32 where f32: From<T> { f32::from(x) * 2.0 }
fn both<T: Into<f64>>(x: T) -> f64 { x.into() }
fn main() { println!("{} {} {} {}", convert(1.1), from(0.1), f32::from(0.3), convert(2.5 * 1.1)); println!("{} {}", both(1.1), f64::from(0.3)); let x: f32 = 0.7.into(); println!("{x}"); }
