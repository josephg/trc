// SPEC 11.5. Temporaries of a `match` or `if let` scrutinee live to the end of the expression, `else` included.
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

enum M {
    No,
    Yes(D),
}
struct H {
    d: D,
    n: i64,
}
impl H {
    fn get(&self) -> &D {
        &self.d
    }
    fn num(&self) -> i64 {
        self.n
    }
    fn opt(&self, c: bool) -> M {
        if c {
            M::Yes(D(self.n + 100))
        } else {
            M::No
        }
    }
}
fn h(n: i64) -> H {
    p(n);
    H { d: D(n), n }
}
fn pick(n: i64) -> i64 {
    let _g = D(90);
    match h(n).num() {
        1 => {
            put(b'a');
            10
        }
        2 => h(5).num(),
        _ => 30,
    }
}
fn main() {
    match h(1).num() {
        1 => put(b'o'),
        _ => put(b'x'),
    }
    put(b';');
    nl();
    match h(2).get() {
        D(n) => p(*n),
    }
    put(b';');
    nl();
    if let 3 = h(3).num() {
        put(b'y');
    }
    put(b';');
    if let 0 = h(4).num() {
        put(b'y');
    } else {
        put(b'n');
    }
    put(b';');
    nl();
    // The bound value drops with the arm, the receiver later.
    if let M::Yes(d) = h(5).opt(true) {
        put(b'b');
        p(d.0);
    } else {
        put(b'n');
    }
    put(b';');
    if let M::Yes(d) = h(6).opt(false) {
        p(d.0);
    } else {
        put(b'n');
    }
    put(b';');
    nl();
    // Nothing is bound: the scrutinee itself is a temporary.
    match h(7).opt(true) {
        M::Yes(_) => put(b'u'),
        M::No => {}
    }
    put(b';');
    match h(8).opt(true) {
        M::Yes(ref d) => p(d.0),
        M::No => {}
    }
    put(b';');
    nl();
    p(pick(1));
    p(pick(2));
    p(pick(3));
    nl();
    // `while let`: one scrutinee for each round.
    let mut i = 0;
    while let M::Yes(d) = h(i).opt(i < 12) {
        i += 5;
        put(b'l');
        p(d.0);
    }
    put(b';');
    nl();
    let x = match h(20).opt(true) {
        M::Yes(d) => d,
        M::No => D(0),
    };
    put(b';');
    p(x.0);
    match (h(30).num(), h(31).opt(true)) {
        (30, M::Yes(d)) => p(d.0),
        _ => {}
    }
    put(b';');
    nl();
}
