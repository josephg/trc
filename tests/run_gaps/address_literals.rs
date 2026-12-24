// A literal that is made an address is a `usize`, but not a sum, which is an `i32`.
const SIX: usize = 6;
struct S<const N: usize = SIX, const C: char = 'c', const M: usize = { SIX * 2 }, const K: usize = N>([u8; N]);

#[allow(unreachable_code, unused_variables)]
fn never() -> u32 {
    let x: ! = return 5;
    let y: u32 = !x;
    !y
}

fn main() {
    let a = 0xffff_ffff_f as *const u8;
    let b = (0x8000_0000_0000) as *mut u16;
    let c = !0 as *const u32;
    let d = 7;
    let e = d as *const u8;
    let f: usize = d;
    println!("{a:?} {b:?} {} {e:?} {f}", c as usize == usize::MAX);
    println!("{:?}", (1 << 4) as *const u8);
    let s: S = S([1; 6]);
    println!("{} {}", s.0.len(), never());
}
