// SPEC 11.5. A variable outside a loop that is moved inside, and set again or not.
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

fn eat(_d: D) {
    put(b'e');
}
fn refill() {
    let mut a = D(0);
    for i in 1..4 {
        eat(a);
        a = D(i);
        put(b',');
    }
    put(b'.');
}
fn once(n: i64) {
    let a = D(1);
    let mut i = 0;
    loop {
        if i == n {
            eat(a);
            break;
        }
        i += 1;
        if i > 3 {
            break;
        }
    }
    put(b'.');
}
fn sometimes() {
    let mut a = D(0);
    for i in 1..7 {
        if i % 3 == 0 {
            eat(a);
            if i == 6 {
                return;
            }
            a = D(i * 10);
        } else if i % 2 == 0 {
            a = D(i);
        }
        put(b',');
    }
}
fn before_continue() {
    let mut i = 0;
    let mut a;
    while i < 5 {
        i += 1;
        a = D(i);
        if i == 2 {
            continue;
        }
        if i == 4 {
            eat(a);
            continue;
        }
        p(a.0);
    }
    put(b'.');
}
fn swap_down(n: i64) -> D {
    let mut a = D(100);
    let mut b = D(200);
    for _ in 0..n {
        let t = a;
        a = b;
        b = t;
    }
    p(b.0);
    a
}
fn nested() {
    let mut a = D(0);
    'o: for i in 1..4 {
        let b = D(i * 10);
        for j in 1..4 {
            if j == i {
                a = b;
                continue 'o;
            }
            if i == 3 {
                eat(b);
                break 'o;
            }
            let _c = D(i * 10 + j);
        }
    }
    put(b'.');
    p(a.0);
}
fn condition() {
    let mut n = 3;
    let mut d = D(n);
    while {
        let old = d;
        n -= 1;
        d = D(n);
        old.0 > 1
    } {
        put(b'w');
    }
    put(b'.');
}
fn main() {
    refill();
    nl();
    once(0);
    once(2);
    once(9);
    nl();
    sometimes();
    nl();
    before_continue();
    nl();
    p(swap_down(2).0);
    p(swap_down(3).0);
    nl();
    nested();
    nl();
    condition();
    nl();
}
