// What is written through is a copy, never the constant.
#![allow(warnings)]
struct P(i32, i32); const K: P = P(1, 2); const A: [i32; 3] = [1, 2, 3]; macro_rules! m { ($e:expr) => { $e } }
fn main() { for _ in 0..2 { [1, 2][1] = 5; [1, 2][1] += 5; [P(1, 2)][0].1 += 5; P(1, 2).1 = 5; (1, 2).0 = 3; [[1, 2], [3, 4]][1][0] = 7; K.0 = 5; A[1] = 6; A[1] += 6; m!([1, 2])[0] = 6; m!(A)[0] += 6; assert!(K.0 + A[1] == 3);
  let r = &mut [1, 2][1]; *r += 1; assert!(*r == 3); let r = &mut A[1]; *r += 1; assert!(*r == 3); let r = &mut P(1, 2).1; *r += 1; assert!(*r == 3); let r = &mut (K).1; *r += 1; assert!(*r == 3); let ref mut q = P(4, 5); q.0 += 1; assert!(q.0 == 5); let ref mut q = K; q.0 += 1; assert!(q.0 == 2); [3, 1, 2].reverse(); [3, 1][0..1][0] = 4; A[..][1] = 6; assert!(A[1] == 2); let (ref mut a, ref b) = (1, 2); *a += *b; assert!(*a == 3); m!([3, 4]).swap(0, 1); let r = &mut m!(A)[2]; *r += 1; assert!(*r == 4); std::mem::swap(&mut A[0], &mut 5); assert!(A[0] == 1); } }
