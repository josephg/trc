// `let x; x = ..;` in constants and const blocks, whose type is only known then.
const A: [u8; 3] = { let mut a; a = [1, 2, 3]; a[1] = 7; a };
const B: &str = { let s; s = "text"; s };
static C: (u32, i64) = { let n; n = 5; let m; m = -9; (n, m) };
const fn twice(x: u32) -> u32 { let y; y = x * 2; y }
const N: usize = { let l; l = B; l.len() };
struct W<const K: usize>;
impl<const K: usize> W<K> { const V: usize = { let v; v = K + 1; v }; fn get(&self) -> usize { const { let k; k = K * 3; k } } }
fn pick<T: Copy>(x: T) -> [T; N] { let r; r = [x; { let c; c = N; c }]; r }
fn main() {
    let w; w = W::<4>;
    let b; b = const { let t; t = (twice(6), B); t };
    println!("{:?} {} {:?} {} {} {} {:?} {}", A, B, C, N, W::<2>::V, w.get(), b, pick(1u8).len());
}
