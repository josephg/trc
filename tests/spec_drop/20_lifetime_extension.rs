// SPEC 11.5. `let x = &temp;` extends the temporary to the end of the block, also inside literals.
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

struct R<'a> {
    r: &'a D,
    n: i64,
}
struct S {
    a: D,
    b: D,
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn same(d: &D) -> &D {
    d
}
fn both(n: i64) -> S {
    S { a: D(n), b: D(n + 1) }
}
fn main() {
    {
        let r = &make(1);
        let _x = D(2);
        put(b'.');
        p(r.0);
    }
    nl();
    {
        // Extended: operands of `&` in struct literals, tuples, arrays.
        let s = R { r: &make(3), n: make(4).0 };
        let t = (&make(5), 6);
        let a = [&make(7), &make(8)];
        put(b'.');
        p(s.r.0 + s.n + t.0 .0 + a[1].0);
    }
    nl();
    {
        // A field of a temporary keeps all of it.
        let f = &both(10).b;
        put(b'.');
        p(f.0);
        // The operand of a call's argument is not extended.
        let n = same(&make(12)).0;
        put(b'.');
        p(n);
    }
    nl();
    {
        let m = &mut make(13);
        m.0 += 1;
        *m = D(20);
        put(b'.');
        p(m.0);
    }
    nl();
    {
        // By a `ref` pattern and through a block.
        let ref r = make(21);
        let S { ref a, ref b } = both(22);
        put(b'.');
        p(r.0 + a.0 + b.0);
        let q = {
            let _i = D(24);
            &make(25)
        };
        put(b'.');
        p(q.0);
    }
    nl();
    {
        let c = &(&make(30), &make(31));
        put(b'.');
        p(c.0 .0);
        let s: &[D] = &[make(32), make(33)];
        p(s[1].0);
    }
    nl();
    for i in 0..2 {
        let r = &D(40 + i);
        p(r.0);
    }
    nl();
}
