// SPEC 11.5. `x = v` evaluates `v`, drops the old value if there is one, then stores.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

struct S {
    a: D,
    b: (D, D),
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn eat(_d: D) {}
fn maybe(c: bool) {
    let mut x = D(1);
    if c {
        eat(x);
    }
    put(b'=');
    x = make(2);
    put(b'.');
    p(x.0);
}
fn uninit(c: bool) {
    let mut x;
    if c {
        x = make(1);
    }
    x = make(2);
    put(b'.');
    x = make(x.0 + 1);
    put(b'.');
}
fn from_itself() {
    let mut x = D(1);
    x = add(x, 1);
    put(b'.');
    x = add(x, 1);
    p(x.0);
}
fn add(d: D, n: i64) -> D {
    D(d.0 + n)
}
fn index(n: i64) -> usize {
    put(b'i');
    n as usize
}
fn main() {
    let mut x = make(1);
    x = make(2);
    put(b'.');
    let y = x;
    x = make(3);
    put(b'.');
    p(y.0);
    nl();
    maybe(true);
    maybe(false);
    nl();
    uninit(true);
    uninit(false);
    nl();
    from_itself();
    nl();
    {
        let mut s = S { a: D(10), b: (D(11), D(12)) };
        s.b.1 = make(13);
        s.b = (make(14), make(15));
        eat(s.b.0);
        put(b'.');
        s.b.0 = make(16);
        put(b'.');
        s = S { b: (make(17), make(18)), a: s.b.0 };
        put(b'.');
        p(s.a.0);
    }
    nl();
    {
        let mut a = [D(20), D(21), D(22)];
        // The value first, then the index, then the drop.
        a[index(1)] = make(23);
        a[index(0)] = make(24);
        put(b'.');
    }
    nl();
    // The old value drops before temporaries of the statement.
    let mut z = D(30);
    z = D(make(31).0 + make(32).0);
    p(z.0);
    let u = z = make(33);
    put(b'.');
    let _ = u;
    nl();
}
