trait Fl { type Un; const M: Self::Un; const N: Self::Un; fn f(x: Self::Un) -> Self::Un; } macro_rules! m { ($f:ty) => { const N: <$f>::Un = 7; } }
impl Fl for f32 { type Un = u32; const M: <Self>::Un = 6; m!(Self); fn f(x: <Self>::Un) -> <Self>::Un { let y: <Self>::Un = x; y + <Self>::M } }
fn main() { println!("{} {} {}", f32::M, f32::N, f32::f(1)); }
