#![allow(overflowing_literals)] fn main() { let x: u8 = 256; assert!(x == 0); let y = 200 as i8; assert!(y == -56); let z: i8 = -129; assert!(z == 127); }
