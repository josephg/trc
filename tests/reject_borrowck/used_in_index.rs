// E0502
// While the index is read, what is indexed is borrowed, by the call of `index` or because its length was looked at.
fn main() {}
fn own(mut x: Vec<u8>) { x[{ x.push(1); 2 }]; } //~ ERROR
fn own_in_own(mut x: Vec<Vec<u8>>) { x[1][{ x = vec![]; 2 }]; } //~ ERROR
fn slice(mut x: &[[u8; 3]]) { x[1][{ x = &[]; 2 }]; } //~ ERROR
fn part(x: &mut [Vec<u8>]) { x[1][{ x[0] = vec![]; 2 }]; } //~ ERROR
