// Literals of small library fns that others take in: `to_degrees` and `to_radians` have two, `lerp` and the like none.
use std::hint::black_box;
trait Turn { fn turn(self) -> Self; }
impl Turn for f64 { fn turn(self) -> f64 { (self.to_degrees() + 0.25).to_radians() * 1e300 / 1e299 } }
impl Turn for f32 { fn turn(self) -> f32 { (self.to_degrees() + 0.25).to_radians() * 1e30 / 1e29 } }
fn main() {
    println!("{:.6} {:.4}", black_box(1.5f64).turn(), black_box(1.5f32).turn());
    println!("{:.6} {:.6} {:.6}", black_box(1.0f64).sin(), black_box(0.5f64).tan(), black_box(2.0f64).exp());
    println!("{:?}", [0.1f64, 2.5, 7.0].iter().map(|x| x.to_degrees().rem_euclid(360.0).round()).collect::<Vec<_>>());
}
