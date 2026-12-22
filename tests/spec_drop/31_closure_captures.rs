// SPEC 11.4 and 11.5. A closure owns its by-value captures; they drop with it, called or not.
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
    b: D,
    n: i64,
}
struct Own {
    d: D,
    n: i64,
}
impl Drop for Own {
    fn drop(&mut self) {
        put(b'O');
        p(self.n);
    }
}
impl D {
    fn val(&self) -> i64 {
        self.0
    }
}
fn s(n: i64) -> S {
    S { a: D(n), b: D(n + 1), n }
}
fn main() {
    {
        // By reference: nothing moves.
        let d = D(1);
        let f = || d.0;
        p(f() + f());
        put(b'.');
    }
    nl();
    {
        let d = D(2);
        let f = move || d.val();
        let _e = D(3);
        p(f() + f());
        put(b'.');
    }
    nl();
    {
        // Never called.
        let d = D(4);
        let _f = move || d.val();
        let g = D(5);
        let _h = || g;
        put(b'.');
    }
    nl();
    {
        // Captures drop in the order of their first use.
        let a = D(6);
        let b = D(7);
        let c = D(8);
        let f = move || b.val() * 100 + c.val() * 10 + a.val();
        p(f());
    }
    nl();
    {
        // Only the field is captured, the rest stays.
        let v = s(10);
        {
            let f = move || v.b.val();
            p(f());
        }
        put(b'.');
        p(v.n);
        p(v.a.0);
    }
    nl();
    {
        // With `move`, a field that is Copy is copied. Its owner stays, also if it has a Drop impl.
        let v = s(20);
        let f = move || v.n;
        put(b'.');
        p(f() + v.a.0);
        let d = D(22);
        let g = move || d.0;
        put(b'.');
        p(g());
    }
    nl();
    {
        // A type with Drop is captured whole if one of its owned fields would move.
        let o = Own { d: D(30), n: 31 };
        {
            let f = move || o.d.val();
            p(f());
        }
        put(b'.');
        let o = Own { d: D(32), n: 33 };
        let r = {
            let f = move || o.n;
            f()
        };
        put(b'.');
        p(r);
    }
    nl();
    {
        // `let _ =` in a body captures nothing.
        let d = D(40);
        {
            let f = move || {
                let _ = d;
            };
            f();
        }
        put(b'.');
    }
    nl();
    {
        // Closures inside closures.
        let d = D(50);
        let e = D(51);
        let f = move || {
            let g = move || e.val();
            put(b'g');
            g() + 1
        };
        p(d.0);
        p(f());
        put(b'.');
    }
    nl();
    {
        // Conditionally captured.
        for i in 0..2 {
            let d = D(60 + i);
            if i == 1 {
                let f = move || d.val();
                p(f());
            }
            put(b',');
        }
    }
    nl();
}
