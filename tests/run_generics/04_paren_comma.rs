// Commas of generic argument lists do not make a tuple; those next to comparisons do.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn say(n: u32) {
    if n > 9 {
        say(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn show(n: u32) {
    say(n);
    unsafe {
        putchar(10);
    }
}
#[derive(Clone, Copy)]
struct Pair<A, B> {
    a: A,
    b: B,
}
#[derive(Clone, Copy)]
enum Ei<A, B> {
    L(A),
    R(B),
}
fn first<A, B>(a: A, _b: B) -> A {
    a
}
fn two<A: Copy, B: Copy>(a: A, b: B) -> (A, B) {
    let r: (A, B) = (first::<(A, B), u8>((a, b), 1));
    r
}
fn main() {
    let (c, d) = (1u32, 2u32);
    let p = Pair { a: 1u64, b: 2u8 };
    let q = unsafe { (&p as *const Pair<u64, u8>).read() };
    let n: u64 = (first::<u64, u8>(q.a, q.b));
    show(n as u32);
    let t = (c < d, d > c);
    show(t.0 as u32 + t.1 as u32);
    let t: (bool, bool) = (c < d, c > d);
    show(t.0 as u32 + t.1 as u32);
    let t: (bool, bool) = (c as u32 * d < d, d > 1);
    show(t.0 as u32 + t.1 as u32);
    let t: (u32, u8) = (first::<(u32, u8), u8>((c, 4), 1));
    show(t.1 as u32);
    let t = (first::<u64, u8>(5, 1), first::<u8, u8>(8, 1));
    show(t.1 as u32);
    let t: (*const Pair<u64, u8>, u8) = (&p as *const Pair<u64, u8>, 3);
    show(unsafe { (*t.0).b } as u32 + t.1 as u32);
    show(two(c, 9u8).1 as u32);
    let e: Ei<u8, u8> = Ei::R(6);
    match e {
        Ei::<u8, u8>::L(x) | Ei::<u8, u8>::R(x) => show(x as u32),
    }
    match e {
        (Ei::<u8, u8>::R(x)) => show(x as u32),
        _ => {}
    }
}
