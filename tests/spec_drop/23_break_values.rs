// SPEC 11.5. Labels, and `break` with a value.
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

fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn find(n: i64) -> D {
    let _g = D(90);
    let mut i = 0;
    let r = loop {
        i += 1;
        let d = make(i);
        let _e = D(10 + i);
        if d.0 == n {
            break d;
        }
        if i > 3 {
            break D(-1);
        }
    };
    put(b'.');
    r
}
fn labels(k: i64) -> i64 {
    let r = 'a: loop {
        let _a = D(1);
        let v = loop {
            let _b = D(2);
            let mut i = 0;
            loop {
                let _c = D(3);
                i += 1;
                if i == k {
                    break 'a i * 100;
                }
                if i == 2 {
                    break;
                }
            }
            break D(4);
        };
        put(b',');
        break v.0;
    };
    put(b'.');
    r
}
fn continues() {
    'o: for i in 0..3 {
        let _a = D(20 + i);
        for j in 0..3 {
            let _b = D(30 + j);
            if j == i {
                continue 'o;
            }
            if i == 2 && j == 1 {
                break 'o;
            }
            let _c = D(40 + j);
        }
        put(b'x');
    }
}
fn temporaries(k: i64) -> i64 {
    let mut n = 0;
    loop {
        n += 1;
        // The value is complete before the temporaries drop.
        let x = make(n).0 + if n == k { break make(50).0 + make(51).0 } else { 1 };
        p(x);
    }
}
fn while_let(k: i64) {
    let mut n = 0;
    'w: while let (d, true) = (make(n), n < 5) {
        n += 1;
        loop {
            let _i = D(60 + n);
            if n == k {
                break 'w;
            }
            if n % 2 == 1 {
                continue 'w;
            }
            break;
        }
        p(d.0);
    }
    put(b'.');
}
fn main() {
    p(find(2).0);
    nl();
    p(find(9).0);
    nl();
    for k in 1..4 {
        p(labels(k));
        put(b'|');
    }
    nl();
    continues();
    nl();
    p(temporaries(2));
    nl();
    while_let(4);
    nl();
    while_let(9);
    nl();
    let d = loop {
        break (D(70), D(71));
    };
    let e = loop {
        let _t = &d;
        break;
    };
    e;
    p(d.1 .0);
    nl();
}
