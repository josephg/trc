// Arrays of a few equal numbers, which are stored as one, and read as one or one by one.
use std::hint::black_box as b;

#[inline(never)] fn eight(x: u8) -> usize { usize::from_ne_bytes([x; 8]) }
#[inline(never)] fn known() -> (u64, u32, u16) { (u64::from_ne_bytes([0xf1; 8]), u32::from_ne_bytes([200; 4]), u16::from_ne_bytes([7; 2])) }
#[inline(never)] fn small(x: u8) -> (u32, u16) { (u32::from_le_bytes([x; 4]), u16::from_be_bytes([x; 2])) }
#[inline(never)] fn signed(x: i8, y: i16, z: i32) -> ([i8; 8], [i16; 4], [i32; 2]) { ([x; 8], [y; 4], [z; 2]) }
#[inline(never)] fn as_words(x: i16) -> [u8; 8] { unsafe { std::mem::transmute([x; 4]) } }
#[inline(never)] fn changed(x: u8, i: usize) -> ([u8; 8], u64) { let mut a = [x; 8]; a[i] = 9; a[1] ^= 3; (a, u64::from_le_bytes(a)) }
#[inline(never)] fn narrow(x: u64) -> [u8; 4] { [x as u8; 4] }
#[inline(never)] fn odd(x: u8) -> ([u8; 3], [u8; 1], [u8; 6], [u16; 3], [u8; 0], [u8; 16]) { ([x; 3], [x; 1], [x; 6], [x as u16 + 1; 3], [x; 0], [x; 16]) }
#[inline(never)] fn in_place(a: &mut [u8; 8], x: u8) -> u64 { *a = [x; 8]; a[2] = a[3].wrapping_add(1); u64::from_le_bytes(*a) }
#[inline(never)] fn in_a_loop(n: u8) -> u64 { let mut s = 0u64; for i in 0..n { let mut a = [i; 8]; a[(i & 7) as usize] += 1; s = s.wrapping_mul(3).wrapping_add(u64::from_le_bytes(a)); } s }
#[inline(never)] fn others(x: bool, c: char, f: f32) -> ([bool; 4], [char; 2], [f32; 2]) { ([x; 4], [c; 2], [f; 2]) }

fn main() {
    println!("{:x} {:x} {:?}", eight(b(10)), eight(b(255)), known());
    println!("{:x?} {:?}", small(b(0xab)), signed(b(-3), b(-300), b(i32::MIN)));
    println!("{:?} {:?} {:?}", as_words(b(-2)), changed(b(200), b(5)), narrow(b(0x1234_5678_9abc_def0)));
    println!("{:?}", odd(b(254)));
    let mut a = [0; 8];
    println!("{:x} {a:?} {:x}", in_place(&mut a, b(255)), in_a_loop(b(40)));
    println!("{a:?} {:?}", others(b(true), b('é'), b(-0.5)));
}
