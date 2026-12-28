// Writes at 32768 and more bytes from the start of a local: such an offset looks like the mark of a value that lives in
// a local, see `Inst::goes`.
#[derive(Clone, Copy)]
struct Far {
    first: u64,
    gap: [u8; 32760],
    a: u64,
    b: u32,
    c: u16,
    d: u8,
    e: f64,
    kind: Kind,
    more: [u64; 3000],
    last: (u8, u64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    None,
    Some(u32),
    Two(u8, u64),
}
#[inline(never)]
fn fill(n: u64) -> Far {
    let mut f =
        Far { first: n, gap: [0; 32760], a: 0, b: 0, c: 0, d: 0, e: 0.0, kind: Kind::None, more: [0; 3000], last: (0, 0) };
    for i in 0..n {
        let x = i * 3 + f.a;
        f.a = x;
        f.b = x as u32 ^ 5;
        f.c = f.b as u16 + 1;
        f.d = (f.c >> 1) as u8;
        f.e += f.d as f64 / 2.0;
        f.kind = if i % 2 == 0 { Kind::Some(f.b) } else { Kind::Two(f.d, x) };
        f.more[2999] = x + f.more[(i % 3) as usize];
        f.more[(i % 3) as usize] = f.more[2999] + 1;
        f.last = (i as u8, x);
    }
    f
}
fn sum<T: Copy + std::ops::Add<Output = T>>(l: &[T; 5000], start: T) -> T {
    let mut all = (start, [start; 5000], start, start);
    for x in l {
        all.2 = all.2 + *x;
        all.3 = all.2 + all.0;
    }
    all.3 + all.1[4999]
}
async fn later(n: u64) -> u64 {
    let mut f = fill(n);
    f.a = Box::pin(async move { n + 1 }).await;
    f.last.1 += f.a;
    f.last.1 + f.a + f.first
}
fn main() {
    for n in [1, 2, 7] {
        let f = fill(n);
        println!("{} {} {} {} {} {} {:?} {} {} {:?}", f.first, f.a, f.b, f.c, f.d, f.e, f.kind, f.more[0], f.more[2999], f.last);
        assert!(f.gap.iter().all(|x| *x == 0));
    }
    println!("{} {}", sum(&[3u64; 5000], 1), sum(&[0.5f64; 5000], 2.0));
    let mut wait = std::pin::pin!(later(5));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    println!("{:?}", wait.as_mut().poll(&mut cx));
}
use std::future::Future;
