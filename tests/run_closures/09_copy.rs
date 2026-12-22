// Closures are Copy and Clone when what they hold is; sizes.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone)]
struct C(i64);
#[derive(Clone, Copy)]
enum Col {
    Red = 3,
    Blue = 7,
}
#[derive(Clone)]
enum Nc {
    X = 1,
    Y,
}
fn use2<F: Fn() -> i64 + Copy>(f: F) -> i64 {
    let g = f;
    f() + g()
}
fn cl<F: Fn() -> i64 + Clone>(f: F) -> i64 {
    let g = f.clone();
    f() * 10 + g()
}
fn size<F>(f: F) -> i64 {
    let _ = f;
    core::mem::size_of::<F>() as i64
}
fn two_of<F: FnMut() -> i64 + Copy>(mut f: F) -> i64 {
    let mut g = f;
    f();
    f();
    g() * 10 + f()
}
fn main() {
    let a = 5;
    let c = C(3);
    p(use2(|| a));
    p(use2(|| a + c.0));
    p(cl(move || c.0));
    let c2 = C(4);
    let f = move || c2.0;
    let g = f.clone();
    p(f() + g());
    let mut n = 0;
    p(two_of(move || {
        n += 1;
        n
    }));
    p(n);
    nl();
    let (x, y, z) = (1u8, 2u32, 3u64);
    p(size(|| 1));
    p(size(|| x));
    p(size(move || x));
    p(size(move || x as u32 + y));
    p(size(move || y as u64 + z));
    p(size(move || {
        let _q = "abc";
        z + z
    }));
    p(size(main));
    p(size(cl::<fn() -> i64>));
    nl();
    let r = Col::Blue;
    let q = Col::Red;
    let k = || r as i64 + q as i64;
    p(k() + k());
    let nc = Nc::Y;
    let k = || match nc {
        Nc::X => 1,
        Nc::Y => 2,
    };
    p(k() + k());
    let k = move || matches_x(&nc.clone());
    p(k() as i64 + k() as i64);
    let j = 1i64;
    let arr = [move || j; 3];
    p(arr[0]() + arr[2]());
    let t = (|x: i64| x + j, 4);
    p((t.0)(t.1));
    nl();
}
fn matches_x(n: &Nc) -> bool {
    match n {
        Nc::X => true,
        Nc::Y => false,
    }
}
