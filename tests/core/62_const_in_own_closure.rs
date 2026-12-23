// A closure in a constant may name that constant: the value is needed when the closure runs.
#[derive(Clone, Copy)] struct T { f: fn(u32) -> T, n: u32 }
const A: T = T { f: |x| T { n: A.n + x, ..A }, n: 5 };
static S: T = T { f: |x| if x == 0 { S } else { (S.f)(x - 1) }, n: 7 };
const B: fn() -> u32 = || C + 1; const C: u32 = { let _ = B; 3 };
const P: (fn(u32) -> u32, [u8; 2]) = (|x| if x < 2 { x } else { P.0(x - 1) + P.0(x - 2) + P.1[0] as u32 }, [1, 2]);
struct G<X>(X); impl<X: Copy + Into<u64>> G<X> { const F: fn(X, u64) -> u64 = |x, n| if n == 0 { x.into() } else { 1 + Self::F(x, n - 1) }; }
fn main() {
    let b = (A.f)(3); assert!(b.n == 8 && (b.f)(4).n == 9); assert!((S.f)(3).n == 7); assert!(B() == 4 && C == 3); assert!((P.0)(10) == 143, "{}", (P.0)(10)); assert!(G::<u8>::F(4, 5) == 9);
}
