use lab::*; struct P { x: i32, t: (u8, bool) } const P0: P = P { x: -3, t: (4, true) }; const A: [u8; 3] = [1, 2, 3]; const O: Option<u8> = Some(A[1]); const N: usize = A.len() + 1;
fn main() { show!(P0.x, P0.t.0, A[2], O, N); let r = &P0; show!(r.t.1); match 2 { 1 => {} x if x == A[1] as i32 => show!("two"), _ => {} } }
