// A method that is not stable gives way to one of a trait with its name, also in a path.
trait From2<S> { type Out; fn cast(_: S) -> Self::Out; }
impl From2<f32> for f64 { type Out = f64; fn cast(s: f32) -> f64 { s as f64 + 1.0 } }
impl From2<f64> for f32 { type Out = Option<f32>; fn cast(s: f64) -> Option<f32> { Some(s as f32) } }
fn main() { println!("{} {:?} {}", f64::cast(1f32), <f32>::cast(2.5), <f64 as From2<f32>>::cast(3.0)); }
