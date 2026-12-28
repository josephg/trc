// An enum with data and an integer type for its discriminant goes through C calls like a struct of the same bytes, in a
// register for integers. Where that type is `u32`, `i32` and some others, it was taken for a vector.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Words {
    A(u32) = 3,
    B(i32) = 5,
}
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Signed {
    A(u32) = -1,
    B = 7,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Around {
    word: Words,
    more: u64,
}
#[inline(never)]
extern "C" fn words(x: Words) -> Words {
    match x {
        Words::A(n) => Words::B(n as i32 + 1),
        Words::B(n) => Words::A(n as u32 + 2),
    }
}
#[inline(never)]
extern "C" fn signed(x: Signed) -> Signed {
    if x == Signed::B { Signed::A(9) } else { Signed::B }
}
#[inline(never)]
extern "C" fn around(x: Around) -> u64 {
    x.more + matches!(x.word, Words::A(1)) as u64
}
#[cfg(not(target_arch = "wasm32"))]
#[repr(C)]
#[derive(Clone, Copy)]
struct Two(u64, u64);

// wasm knows the types of fns, and passes these as addresses.
#[cfg(not(target_arch = "wasm32"))]
fn as_integers() {
    let w: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(words as extern "C" fn(Words) -> Words) };
    println!("{:x} {:x}", w(3 | 40 << 32), w(5 | 50 << 32));
    let s: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(signed as extern "C" fn(Signed) -> Signed) };
    println!("{:x} {}", s(7), s(0xffff_ffff | 1 << 32) as u32);
    let a: extern "C" fn(Two) -> u64 = unsafe { std::mem::transmute(around as extern "C" fn(Around) -> u64) };
    println!("{}", a(Two(3 | 1 << 32, 100)));
}
fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    as_integers();
    println!("{:?} {:?} {}", words(Words::A(1)), signed(Signed::B), around(Around { word: Words::B(1), more: 5 }));
}
