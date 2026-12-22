// An index that is not within is found when the program runs, constant or not.
#![allow(unconditional_panic)]
const KA: [i32; 2] = [1, 2]; const IX: usize = 2;
fn main() { let mut n = 0; if n == 1 { let a = &[1, 2, 3][4]; let b = &KA[2]; let c = &KA[IX]; let d = &{ [1, 2, 3][4] }; let e = &[0; 3][3]; n = *a + *b + *c + *d + *e; } if n == 0 { let q = &[1, 2, 3][IX + 2]; } }
