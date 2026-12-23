type A = [u32; { struct Z; 2 }];
enum E { A = { enum F { B = 5 } F::B as isize } }
struct S<const N: usize>; impl S<{ fn f() {} 1 }> { fn n(&self) -> i32 { 1 } } impl S<{ impl Q for u8 {} const K: usize = 2; K }> { fn n(&self) -> i32 { 2 } }
trait Q { fn q(&self) -> i32 { 9 } }
fn main() { let x: A = [1, 2]; let r = E::A as i32 - 5 + x[1] as i32 - 2 + S::<1>.n() + S::<2>.n() - 3 + 3u8.q() - 9; assert!(r == 0); }
