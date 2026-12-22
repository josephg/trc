// SPEC 11.5 and 8.1. Owned arguments drop in the callee, borrowed temporaries after the call's statement.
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

struct Acc {
    n: i64,
}
impl Acc {
    fn add(&mut self, d: D) -> &mut Acc {
        self.n += d.0;
        put(b'+');
        self
    }
    fn peek(&mut self, d: &D) -> &mut Acc {
        self.n += d.0;
        put(b'?');
        self
    }
}
impl Drop for Acc {
    fn drop(&mut self) {
        put(b'A');
        p(self.n);
    }
}
impl D {
    fn plus(self, o: D) -> D {
        D(self.0 + o.0)
    }
    fn join(&self, o: &D) -> D {
        D(self.0 * 100 + o.0)
    }
    fn val(&self) -> i64 {
        self.0
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn three(a: D, _b: &D, _c: D) -> i64 {
    put(b'3');
    a.0
}
fn acc(n: i64) -> Acc {
    Acc { n }
}
fn len(s: &[D]) -> i64 {
    s.len() as i64
}
fn main() {
    p(three(make(1), &make(2), make(3)));
    nl();
    p(make(1).plus(make(2)).plus(make(3)).val());
    nl();
    p(make(1).join(&make(2)).join(&make(3)).val());
    nl();
    acc(100).add(make(1)).peek(&make(2)).add(make(3));
    put(b';');
    let n = acc(200).peek(&make(4)).n;
    put(b';');
    p(n);
    nl();
    p(len(&[make(1), make(2)]) + len(&[make(3)]));
    nl();
    // Nested calls.
    p(three(make(1).plus(make(2)), &make(3).join(&make(4)), D(make(5).val())));
    nl();
    let d = D(10);
    let s = d.join(&d).plus(d);
    put(b';');
    p(s.0);
    nl();
}
