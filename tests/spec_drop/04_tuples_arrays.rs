// SPEC 11.5. Tuples and arrays drop their elements in index order.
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

struct Two {
    a: [D; 2],
    b: (D, [D; 1]),
}
fn d(n: i64) -> D {
    p(n);
    D(n)
}
fn eat(_a: [D; 2]) {
    put(b'e');
}
fn array(n: i64) -> [D; 3] {
    [D(n), D(n + 1), D(n + 2)]
}
fn main() {
    {
        let _t = (d(1), 5u8, d(2));
        put(b'.');
    }
    nl();
    {
        let a = [d(1), d(2), d(3)];
        p(a[1].0);
        p(a.len() as i64);
    }
    nl();
    {
        let _n = [[D(1), D(2)], [D(3), D(4)]];
        let _m = ((D(5), D(6)), [(D(7), D(8)), (D(9), D(10))]);
    }
    nl();
    {
        let none: [D; 0] = [];
        p(none.len() as i64);
        let _one = (D(1),);
    }
    nl();
    {
        let t = Two { b: (D(1), [D(2)]), a: [D(3), D(4)] };
        p(t.b.1[0].0);
    }
    nl();
    {
        let mut a = array(1);
        a[1] = D(20);
        put(b'.');
        let mut i = 0;
        while i < 3 {
            a[i] = D(30 + a[i].0);
            i += 1;
        }
        put(b'.');
    }
    nl();
    {
        let mut t = (D(1), D(2));
        t.0 = D(3);
        put(b'.');
        t = (D(4), D(5));
        put(b'.');
        p(t.1 .0);
    }
    nl();
    eat([D(1), D(2)]);
    let a = [D(3), D(4)];
    eat(a);
    // Of a result only one element is used.
    p(array(5)[1].0);
    nl();
    let mut big = [(D(0), 0u8), (D(1), 1), (D(2), 2), (D(3), 3), (D(4), 4), (D(5), 5), (D(6), 6), (D(7), 7), (D(8), 8)];
    for i in 0..big.len() {
        big[i].1 += 1;
        big[i].0 .0 += 10;
    }
    big[4] = (D(100), 0);
    nl();
}
