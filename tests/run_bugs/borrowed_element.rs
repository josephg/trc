// The address of an element of a constant is in the constant: C code reads on from there.
const K: [u32; 4] = [1, 2, 3, 4]; struct S { a: [u16; 2], b: u32 } const T: S = S { a: [5, 7], b: 6 };
const H: *const u8 = &b"world\0"[0]; static N: &u8 = &b"static\0"[1];
extern "C" { fn strlen(p: *const i8) -> usize; }
fn at(p: &u8, n: isize) -> u8 { unsafe { *(p as *const u8).offset(n) } }
fn main() {
    println!("{} {}", at(&b"xyz"[0], 2), at(&b"xyz"[1], -1));
    unsafe {
        println!("{} {} {}", strlen(&b"hello\0"[0] as *const u8 as *const i8), strlen(H as *const i8), strlen(N as *const u8 as *const i8));
        println!("{} {}", *(&K[1] as *const u32).add(2), *(&T.a[0] as *const u16).add(1));
        println!("{}", *(&"hey".as_bytes()[0] as *const u8).add(1));
    }
    let l: &'static u8 = &b"ab"[1]; let s: &'static [u8] = &b"abcd"[1..]; println!("{l} {s:?} {}", T.b);
}
