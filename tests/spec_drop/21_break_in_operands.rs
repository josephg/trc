// SPEC 11.5. `break` and `continue` in the middle of an expression drop the operands that are already there.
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
impl S {
    fn sum(self, d: D) -> i64 {
        self.a.0 + self.b.0 + self.n + d.0
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn three(a: D, b: &D, c: i64) -> i64 {
    put(b'3');
    a.0 + b.0 + c
}
fn args() {
    for i in 0..4 {
        let _l = D(90 + i);
        let r = three(
            make(1),
            &make(2),
            if i == 1 {
                continue;
            } else if i == 3 {
                break;
            } else {
                i
            },
        );
        p(r);
        put(b'|');
    }
}
fn fields() {
    let mut i = 0;
    loop {
        i += 1;
        let s = S { b: make(3), a: if i == 2 { break } else { make(4) }, n: if i == 1 { continue } else { 1 } };
        p(s.n);
    }
}
fn elements(k: i64) {
    let mut i = 0;
    while i < 3 {
        i += 1;
        let t = (make(5), [make(6), if i == k { break } else { make(7) }], make(8));
        p(t.1[1].0);
        let e = [(make(9), 1), (make(10), if i == k - 1 { continue } else { 2 })];
        p(e[1].1);
    }
}
fn receiver() {
    for i in 0..3 {
        let n = S { a: make(11), b: make(12), n: i }.sum(if i == 1 { continue } else { make(13) });
        p(n);
    }
}
fn operators() {
    for i in 0..3 {
        let n = make(14).0 + if i == 0 { continue } else { make(15).0 } * if i == 2 { break } else { 2 };
        p(n);
    }
}
fn assign() {
    let mut x = D(20);
    let mut a = [D(21), D(22)];
    for i in 0..4 {
        x = D(three(make(23), &x, if i == 1 { continue } else { i }));
        a[if i == 2 { break } else { 1 }] = make(24);
    }
    put(b'.');
    p(x.0);
}
fn main() {
    args();
    nl();
    fields();
    nl();
    elements(1);
    put(b'|');
    elements(2);
    nl();
    receiver();
    nl();
    operators();
    nl();
    assign();
    nl();
}
