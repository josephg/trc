// SPEC 11.5. A shadowed variable lives on to the end of its block.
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

fn inc(d: D) -> D {
    D(d.0 + 1)
}
fn param(d: D) {
    let d = D(d.0 + 10);
    let d = D(d.0 + 10);
    p(d.0);
}
fn main() {
    {
        let x = D(1);
        let x = D(x.0 + 1);
        let x = D(x.0 + 1);
        p(x.0);
    }
    nl();
    {
        let x = D(10);
        let x = inc(x);
        put(b'.');
        let x = inc(x);
        p(x.0);
    }
    nl();
    {
        let x = D(20);
        {
            let x = D(21);
            p(x.0);
        }
        p(x.0);
        let x = x.0;
        p(x);
    }
    nl();
    param(D(30));
    nl();
    let x = (D(40), D(41));
    if let (x, _) = x {
        p(x.0);
    }
    put(b'.');
    for x in 0..2 {
        let x = D(50 + x);
        let y = &x;
        let x = D(60 + y.0);
        p(x.0);
    }
    nl();
}
