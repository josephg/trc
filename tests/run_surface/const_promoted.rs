// edition: 2024
// What a reference in a fn may promote, and lengths that name parameters.
fn z<T>() -> usize { let a = [0u8; std::mem::size_of::<*mut T>()]; a.len() }
fn f21() -> &'static usize { &(std::mem::size_of::<u64>() + 1) }
trait T { const N: u32; fn g() -> u32 { *&(100 / Self::N) } } impl T for u8 { const N: u32 = 7; }
const D: i32 = 3; const DS: [u8; 3] = [4, 5, 6]; const IX: usize = 2;
fn q() -> &'static i32 { &(9 / D) }
fn r() -> &'static u8 { &DS[IX] }
fn p() -> &'static *const i32 { &(&1 as *const i32) }
fn n() -> bool { fn f(_: &str) {} let a: fn(&str) = f; a == f }
fn m(x: u64) -> bool { x > u32::MAX as _ }
struct S<const N: usize>; impl<const N: usize> S<N> { fn k(&self) -> usize { N } }
macro_rules! p { ($a:tt) => { fn mm<const N: usize>() -> usize { S::<$a>.k() } } } p!({ N });
fn main() { println!("{} {} {} {} {} {} {} {} {} {}", z::<u8>(), f21(), u8::g(), q(), r(), unsafe { **p() }, n(), m(3), m(1 << 40), mm::<6>()); }
