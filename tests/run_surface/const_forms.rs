// edition: 2024
// Constants, statics, const blocks, associated and generic constants, lengths, discriminants.
use std::cell::Cell;
const A: i32 = 1 + 2 * 3;
const fn twice(x: i32) -> i32 { x * 2 }
const B: i32 = twice(A);
static S: [u8; B as usize] = [7; 14];
struct P { x: i32, y: &'static str }
impl P { const ORIGIN: P = P { x: 3, y: "o" }; const N: usize = 4; const fn new(x: i32) -> P { P { x, y: "new" } } }
static R: &P = &P::new(9);
const OR: Option<&P> = Some(&P::new(11));
trait T { const V: usize; const W: usize = Self::V + 1; }
impl T for u8 { const V: usize = 5; }
impl T for u16 { const V: usize = 6; const W: usize = 100; }
fn w<X: T>() -> usize { X::W }
enum E { A = 3, B = A as isize + 10, C }
struct Arr<const N: usize>([u8; N]);
impl<const N: usize> Arr<N> { const LEN: usize = N * 2; fn len(&self) -> usize { Self::LEN + const { N + 1 } } }
static C: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5);
thread_local!(static TL: Cell<i32> = const { Cell::new(8) });
const fn fact(n: u64) -> u64 { if n == 0 { 1 } else { n * fact(n - 1) } }
const TABLE: [u64; 10] = { let mut t = [0; 10]; let mut i = 0; while i < 10 { t[i] = fact(i as u64); i += 1; } t };
fn main() {
    println!("{A} {B} {} {}", S.len(), S[3]);
    println!("{} {} {}", R.x, R.y, OR.unwrap().x);
    println!("{} {} {}", P::ORIGIN.x, P::ORIGIN.y, [0u8; P::N].len());
    println!("{} {}", w::<u8>(), w::<u16>());
    println!("{} {} {}", E::A as i32, E::B as i32, E::C as i32);
    println!("{} {}", Arr([0; 3]).len(), Arr::<{ P::N + 1 }>([0; 5]).len());
    println!("{}", C.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    TL.with(|c| println!("{}", c.get()));
    println!("{:?}", TABLE);
}
