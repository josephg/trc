//@ a.rs:
/// The closure and the constant are what this fn hands out: whoever asks gets the same ones. And the closure calls the fn that it is in.
pub fn pick() -> (fn(u64) -> u64, &'static [u64; 64]) {
    (|x| if x < 2 { 1 } else { x * pick().0(x - 1) }, &[7; 64])
}
//@ main.rs: a io
fn main() {
    // One is asked for by a call, the other by a fn of the library that takes the body in.
    let (f, c) = a::pick();
    let (g, d) = Some(()).map(|_| a::pick()).unwrap();
    io::n((f as usize == g as usize) as i64);
    io::n(std::ptr::eq(c, d) as i64);
    io::n((f(5) + g(6) + c[1] + d[2]) as i64);
}
//@ expected
1
1
854
