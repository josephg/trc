// SPEC 11.5. A value's own `drop` runs first, then its fields in order of declaration, whatever the literal's order.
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

struct Plain {
    a: D,
    n: i64,
    b: D,
}
struct Own {
    x: D,
    y: Plain,
    n: i64,
}
impl Drop for Own {
    fn drop(&mut self) {
        put(b'O');
        p(self.n);
        self.n = 0;
    }
}
struct Tup(D, i64, D);
struct Deep {
    first: Own,
    second: Tup,
}
// Drop on a type whose fields need no dropping, inside a type without Drop.
struct Leaf {
    n: u8,
}
impl Drop for Leaf {
    fn drop(&mut self) {
        put(self.n);
    }
}
struct Tree {
    l: Leaf,
    m: (Leaf, Leaf),
    r: Leaf,
}
// References and raw pointers never drop what they point to.
struct View<'a> {
    r: &'a D,
    q: *const D,
}
fn plain(n: i64) -> Plain {
    Plain { b: D(n), n: 7, a: D(n + 1) }
}
fn main() {
    {
        let v = plain(1);
        p(v.n);
    }
    nl();
    {
        let _o = Own { n: 5, y: plain(10), x: D(12) };
    }
    nl();
    {
        let _t = Tup(D(1), 0, D(2));
    }
    nl();
    {
        let d = Deep { second: Tup(D(20), 1, D(21)), first: Own { x: D(22), y: plain(23), n: 9 } };
        p(d.first.y.b.0);
        p(d.second.1);
    }
    nl();
    {
        let t = Tree { r: Leaf { n: b'd' }, l: Leaf { n: b'a' }, m: (Leaf { n: b'b' }, Leaf { n: b'c' }) };
        put(t.m.1.n);
        put(b':');
    }
    nl();
    let d = D(30);
    {
        let v = View { r: &d, q: &d };
        p(v.r.0);
        p(unsafe { (*v.q).0 });
        let w = View { r: v.r, q: v.q };
        p(w.r.0);
    }
    put(b'.');
    nl();
}
