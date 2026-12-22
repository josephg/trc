// Values whose type only a later statement fixes: every register class, through every place a value can go.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

#[derive(Clone, Copy)]
struct Big {
    a: u64,
    b: u8,
    c: u64,
}
#[derive(Clone, Copy)]
enum Dir {
    Up,
    Down,
}
enum Opt<T> {
    No,
    Yes(T),
}

static BYTES: [u8; 40] = [1; 40];
static WORDS: [u64; 4] = [3, 4, 5, 6];

// A value of a type that only the context determines.
fn get<T>() -> T {
    unsafe { (&BYTES as *const [u8; 40] as *const T).read() }
}
fn at<T>(p: &[u64; 4]) -> T {
    unsafe { (p as *const [u64; 4] as *const T).read() }
}
fn same<T>(a: T, _b: &T) -> T {
    a
}
fn swap<A, B>(a: A, b: B) -> (B, A) {
    (b, a)
}
fn u8_(x: u8) -> u64 {
    x as u64
}
fn i32_(x: i32) -> u64 {
    x as u64
}
fn u64_(x: u64) -> u64 {
    x
}
fn big(x: Big) -> u64 {
    x.a + x.b as u64 + x.c
}
fn bool_(x: bool) -> u64 {
    x as u64 + 10
}
fn dir(d: Dir) -> u64 {
    match d {
        Dir::Up => 100,
        Dir::Down => 200,
    }
}
fn slice(s: &[u64]) -> u64 {
    let mut t = s.len() as u64;
    for i in 0..s.len() {
        t += s[i];
    }
    t
}
fn unit(_: ()) -> u64 {
    9
}

fn lets() {
    let a = get();
    let b = get();
    let c = get();
    let d = get();
    let e = get();
    let f = get();
    line(u8_(a));
    line(i32_(b));
    line(u64_(c));
    line(big(d));
    line(bool_(e));
    line(dir(f));
    line(u8_(a) + u64_(c));
    let u = get();
    line(unit(u));
}
fn copies() {
    let a = get();
    let b = a;
    let mut c = b;
    line(u8_(c));
    c = 7;
    line(u8_(c));
    line(u8_(a));
    let r = &b;
    line(u8_(*r));
    let x = at(&WORDS);
    let y = &x;
    line(big(*y));
}
fn fat() {
    let w: [&[u64]; 1] = [&WORDS];
    let p = &w as *const [&[u64]; 1];
    let s = unsafe { read(p) };
    let t = s;
    line(slice(t));
    line(slice(s));
}
unsafe fn read<A, B>(p: *const A) -> B {
    (p as *const B).read()
}
fn branches(k: u32) -> u64 {
    let x = if k == 0 {
        get()
    } else if k == 1 {
        5
    } else {
        get()
    };
    let y = match k {
        0 => get(),
        1 => get(),
        _ => Big { a: 1, b: 2, c: 3 },
    };
    let z = loop {
        if k == 1 {
            break get();
        }
        if k > 1 {
            break 'q';
        }
        break get();
    };
    let v;
    if k == 0 {
        v = get();
    } else {
        v = 40u16;
    }
    let s = if k == 0 { at(&WORDS) } else { (1u8, 2u64) };
    u8_(x) + big(y) + (z as u32 as u64 & 1) + v as u64 + s.1
}
fn containers() {
    let a = [get(), get(), get()];
    let b = [get(); 3];
    let t = (get(), 5, get());
    let o = Opt::Yes(get());
    line(u8_(a[1]));
    line(u64_(b[2]));
    line(bool_(t.0));
    line(i32_(t.2) + t.1);
    if let Opt::Yes(v) = o {
        let w = v;
        line(u64_(w));
    }
    let n = Opt::No;
    match n {
        Opt::Yes(q) => line(big(q)),
        Opt::No => line(0),
    }
    let (p, q) = swap(get(), get());
    line(u8_(p));
    line(big(q));
}
fn args() {
    let a = get();
    let b = same(a, &3u8);
    line(b as u64);
    let c = same(get(), &Dir::Up);
    line(dir(c));
    let d = get();
    let e = same(d, &get());
    line(u64_(e));
}
fn ops() {
    let a = get();
    let b: u32 = 5;
    line((b + same(a, &b)) as u64);
    let c = get();
    line((same(c, &b) < b) as u64);
    let d = get();
    if d {
        line(1);
    }
    let mut e = 1u8;
    e += same(get(), &e);
    line(e as u64);
    match get() {
        0u8 => line(0),
        1..=4 => line(14),
        _ => line(99),
    }
    let mut t = 0;
    for i in get()..5u8 {
        t += i as u64;
    }
    line(t);
    e = {
        let z = get();
        z
    };
    line(e as u64);
}
// The same inside a generic body: the variable may turn out to be a parameter.
fn generic<T, U>(k: bool, d: T, f: fn_t) -> (T, U) {
    let a = get();
    let b = if k { a } else { d };
    let c = get();
    let r = (b, c);
    let _ = f;
    r
}
#[allow(non_camel_case_types)]
type fn_t = u8;

fn main() {
    lets();
    copies();
    fat();
    line(branches(0));
    line(branches(1));
    line(branches(2));
    containers();
    args();
    ops();
    let (a, b): (u8, Big) = generic(true, 9, 0);
    line(a as u64 + big(b));
    let (a, b): (Big, u16) = generic(false, Big { a: 5, b: 6, c: 7 }, 0);
    line(big(a) + b as u64);
}
