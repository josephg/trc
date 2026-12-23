// `<_>::f()`: one trait has an `f`, and the result tells the type. `3.0.f()` finds the impl for `&f32`.
trait U { fn from8(x: u8) -> Self; fn mine() -> u8 { 7 } } impl U for u32 { fn from8(x: u8) -> u32 { x as u32 } }
trait V2 { fn into32(self) -> u32; } impl V2 for &f32 { fn into32(self) -> u32 { *self as u32 } }
fn main() { let x: u32 = <_>::from8(3); println!("{x}"); let y: u32 = 3.0.into32(); println!("{y}"); }
