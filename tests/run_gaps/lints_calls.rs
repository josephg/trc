// What is called may change what it holds, and what is assigned is used.
#![deny(unused_mut, unused_must_use)]
fn fill<F: FnMut(usize) -> u8>(mut f: F) -> [u8; 3] { [f(0), f(1), f(2)] }
fn each(mut f: impl FnMut(u8), l: &[u8]) { for x in l { f(*x); } }
fn cut(a: &str, b: &str) -> bool {
    let (mut a, mut b) = (a, b);
    let mut n;
    loop {
        a = a.trim();
        b = b.trim();
        n = a.len();
        match (a.is_empty(), b.is_empty()) { (true, true) => return true, (false, false) => {} _ => return false }
        if a[..1] != b[..1] { return n == 0; }
        a = &a[1..];
        b = &b[1..];
    }
}
fn main() {
    let mut n = 0;
    println!("{:?}", fill(|i| { n += i as u8; n }));
    let mut sum = 0;
    each(|x| sum += x, &[1, 2, 3]);
    println!("{sum} {} {}", cut("a b ", " ab"), cut("a", "b"));
}
