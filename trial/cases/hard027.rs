use lab::*; const N: usize = 3 + 1;
const T: (u8, bool) = (7, !false);
fn main() { show!(N * 2, T.0, T.1); let a = [1, 2, 3, 4, 5]; show!(a[N]); }
