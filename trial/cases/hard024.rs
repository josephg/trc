use lab::*; fn main() { let a = [7; 4]; let i = 2; let _: i64 = a[i]; show!(a[i], a.len()); let s = [None::<u8>; 3]; show!(s[2]); }
