// Arrays that are filled with one number, 65536 and more bytes from the start of a local.
#[derive(Clone)]
struct Far {
    first: [u8; 8],
    gap: [u8; 65536],
    bytes: [u8; 8],
    halves: [u16; 2],
    words: [u32; 2],
    signs: [i8; 4],
    end: u64,
}
#[inline(never)]
fn far(x: u8, y: u32) -> Far {
    Far { first: [1; 8], gap: [0; 65536], bytes: [x; 8], halves: [x as u16; 2], words: [y; 2], signs: [-3; 4], end: 9 }
}
#[inline(never)]
fn again(f: &mut Far, x: u8) -> u64 {
    f.bytes = [x; 8];
    u64::from_le_bytes(f.bytes)
}
fn main() {
    let mut f = far(7, 0x1234_5678);
    println!("{:?} {:?} {:?} {:x?} {:?} {}", f.first, f.bytes, f.halves, f.words, f.signs, f.end);
    println!("{:x} {}", again(&mut f, 0x5a), f.gap.iter().all(|b| *b == 0));
    let g = Far { bytes: [2; 8], words: [3; 2], ..f.clone() };
    println!("{:?} {:?} {:?} {:?} {}", g.first, g.bytes, g.words, g.halves, g.gap.iter().map(|b| *b as u32).sum::<u32>());
}
