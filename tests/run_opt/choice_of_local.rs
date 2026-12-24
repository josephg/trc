// A choice by a `bool` that is a local with a higher number than its fn has instructions. Found by difftest --fuzz.
fn id(_: i32, v: isize) -> isize { v }
fn same(_: i32, v: bool) -> bool { v }
static mut G: isize = 49;
#[allow(dead_code)]
enum E { A, B(bool, u32), C { f: (u64, u64), g: u8 } }
fn show(e: &E) { match e { E::A => {} E::B(..) => {} E::C { .. } => {} } }
#[allow(clippy::all, unused)]
fn f(a: (u64, char, u8, i8), p: &mut bool, b: &mut u8, e: E, n: u32, d: &mut i8, l: &[u32], s: &str, mut i: isize) -> (bool,) {
    if (n >= n || 55u16 == 46) && same(1, 1i32 > 32i32) {
        unsafe { G = G.wrapping_sub(id(2, i)); }
        if let t = if *p { (268435456u64,) } else { (a.0,) } {
            if let 8 = !127i8 { *p = *p || *p; }
        } else { show(&e); }
    }
    ((if true { *p } else { *p }) & (if *p { *p } else { let t: u8 = a.2; *p }),)
}
fn main() {
    let (mut p, mut b, mut d) = (true, 1, 2);
    println!("{:?}", f((1, 'a', 2, 3), &mut p, &mut b, E::A, 3, &mut d, &[1], "a", 5));
    p = false;
    println!("{:?}", f((1, 'a', 2, 3), &mut p, &mut b, E::B(true, 1), 3, &mut d, &[1], "a", 5));
}
