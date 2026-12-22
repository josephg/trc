static X: [u8; { let a: i32 = *Y; 3 }] = [0; 3]; static Y: &i32 = &Z; static Z: i32 = X[0] as i32; fn main() {}
