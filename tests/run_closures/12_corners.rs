// Corners of capturing: patterns, slices, late types, temporaries, dead code.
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
struct Tok(i64);
fn eat(t: Tok) -> i64 {
    t.0
}
struct Buf {
    d: [u8; 8],
    len: usize,
}
impl Buf {
    fn part(&self, a: usize) -> &[u8] {
        &self.d[a..self.len]
    }
    fn part_mut(&mut self) -> &mut [u8] {
        &mut self.d[..self.len]
    }
    fn fill<F: FnMut(usize) -> u8>(&mut self, mut f: F) {
        let n = self.len;
        for i in 0..n {
            self.d[i] = f(i);
        }
    }
}
fn never(c: bool) -> i64 {
    let f = |x: i64| {
        if c {
            return x;
        }
        loop {}
    };
    f(3)
}
fn both<T: Copy>(t: T) -> [T; 2] {
    let s = [t, t];
    let r = &s;
    let f = |i: usize| r[i];
    [f(0), f(1)]
}
fn main() {
    let t = (1i64, (2i64, Tok(3)), [4i64, 5]);
    let f = || {
        let (a, (b, _), c) = &t;
        *a + *b + c[1]
    };
    p(f() + f());
    let f = || {
        let (a, (b, x), _) = t;
        a + b + eat(x)
    };
    p(f());
    let mut b = Buf { d: [1, 2, 3, 4, 5, 6, 7, 8], len: 5 };
    let f = |i| b.part(1)[i] as i64;
    p(f(0) + f(3));
    let mut g = |i: usize, x| b.part_mut()[i] = x;
    g(0, 50);
    g(4, 60);
    p(b.d[0] as i64 + b.d[4] as i64);
    let base = b.len as u8;
    b.fill(|i| i as u8 * base);
    p(b.d[3] as i64);
    {
        let s = &mut b.d[2..];
        let mut h = |x: u8| {
            s[0] += x;
            s.len()
        };
        p(h(1) as i64 + h(2) as i64);
    }
    p(b.d[2] as i64);
    nl();
    p(never(true));
    p(both(7i64)[1] + both((1u8, 2i64))[0].1);
    let v;
    let w;
    let f = |x| {
        let y = x;
        y
    };
    v = f(300);
    w = v;
    p(w);
    let big: i64 = w;
    p(big);
    // Values read before a call that changes them.
    let mut n = 1;
    let mut inc = |by: i64| {
        n += by;
        n
    };
    let r = inc(1) * 100 + inc(2) * 10 + inc(3);
    p(r + n);
    let mut m = 5;
    let mut f = || {
        let old = m;
        m = 9;
        let g = |x: i64| x + old;
        g(m)
    };
    p(f());
    p(f());
    p(m);
    // Two closures share a variable.
    let c = Tok(4);
    let a1 = || c.0 + 1;
    let a2 = || c.0 + a1();
    p(a1() + a2());
    // A reference to a reference, and raw pointers.
    let mut q = 3i64;
    let pq = &mut q as *mut i64;
    let f = |d: i64| unsafe {
        *pq += d;
        *pq
    };
    p(f(1) + f(1));
    let rr = &&c;
    let f = move || rr.0;
    p(f());
    let s = "abc";
    let ss = &s;
    let f = move || ss.len() + s.as_bytes()[1] as usize;
    p(f() as i64);
    nl();
    if false {
        let f = || eat(c);
        f();
    }
    let x = 5;
    let r = (|| {
        if x > 3 {
            return 1;
        };
        2
    })();
    p(r);
    let _ = || panic_(0);
    let id = |x: Tok| x;
    p(eat(id(id(Tok(6)))));
    let mut arr = [[0i64; 3]; 2];
    let mut set = |i: usize, j: usize| {
        arr[i][j] = (i * 3 + j) as i64;
        arr[i]
    };
    p(set(1, 2)[2]);
    set(0, 1);
    p(arr[0][1] + arr[1][2]);
    nl();
}
fn panic_(z: i64) -> i64 {
    1 / z
}
