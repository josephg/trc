// References, reborrows, auto-ref/deref, coercions, returned references.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
struct Counter {
    n: i64,
    hist: [i64; 4],
}

struct Wrapper<'a> {
    c: &'a mut Counter,
    label: i64,
}

impl Counter {
    fn get(&self) -> i64 {
        self.n
    }
    fn bump(&mut self) -> &mut Counter {
        self.hist[(self.n % 4) as usize] = self.n;
        self.n += 1;
        self
    }
    fn slot(&mut self, i: usize) -> &mut i64 {
        &mut self.hist[i]
    }
}

impl<'a> Wrapper<'a> {
    fn twice(&mut self) -> i64 {
        self.c.bump().bump();
        self.c.get() + self.label
    }
}

fn incr(x: &mut i64) {
    *x += 1;
}
fn incr_twice(x: &mut i64) {
    incr(x);
    incr(&mut *x);
}
fn larger<'a>(a: &'a i64, b: &'a i64) -> &'a i64 {
    if *a > *b {
        a
    } else {
        b
    }
}
fn swap(a: &mut i64, b: &mut i64) {
    let t = *a;
    *a = *b;
    *b = t;
}
fn read(x: &i64) -> i64 {
    *x
}

fn main() {
    let mut a = 5;
    let mut b = 9;
    incr_twice(&mut a);
    p(a);
    swap(&mut a, &mut b);
    p(a);
    p(b);
    p(*larger(&a, &b));
    let m = &mut a;
    p(read(m)); // &mut T -> &T
    *m = 1;
    p(a);
    nl();

    let mut c = Counter { n: 10, hist: [0; 4] };
    c.bump().bump().bump();
    *c.slot(3) = 33;
    *c.slot(0) += 7;
    for i in 0..4 {
        p(c.hist[i]);
    }
    p(c.get());
    let r = &c;
    let rr = &r;
    p(rr.get()); // two derefs
    p(rr.n + (**rr).n);
    nl();

    let mut w = Wrapper { c: &mut c, label: 1000 };
    p(w.twice());
    w.c.n = 0;
    p(w.twice());
    p(c.n);
    nl();

    // References to temporaries and to fields / elements.
    let t = &(a + 41);
    p(*t);
    let e = &mut c.hist[2];
    *e = -8;
    let e2 = &c.hist;
    p(e2[2]);
    p(e2.len() as i64);
    let y = &mut (1i64, 2i64);
    y.0 += 5;
    p(y.0 * y.1);
    nl();
}
