use lab::*; #[derive(Clone, Copy)] struct A { v: [u8; 3], n: usize } fn bump(mut a: A) -> A { a.v[a.n] += 5; a.n = (a.n + 1) % 3; a }
fn main() { let a = A { v: [1, 2, 3], n: 0 }; let b = bump(bump(a)); show!(a.v[0], b.v[0], b.v[1], b.n); let mut g = [[0u8; 2]; 2]; g[1][0] = 7; let h = g; g[0][1] = 1; show!(h[1][0], h[0][1], g[0][1]); for x in b.v.iter() { show!(x) } }
