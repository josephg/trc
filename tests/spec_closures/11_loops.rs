// SPEC 11.4. Closures made in loops capture that iteration's variables; loops, labels and `break` inside
// closures.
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

fn call<F: FnMut(i64) -> i64>(mut f: F, x: i64) -> i64 {
    f(x)
}
fn repeat<F: FnMut(usize) -> bool>(mut f: F) -> usize {
    let mut i = 0;
    while f(i) {
        i += 1;
    }
    i
}
fn main() {
    let mut t = 0;
    for i in 0..4 {
        let sq = i * i;
        let f = move |x| x * 10 + sq + i;
        t += call(f, i);
    }
    p(t);
    // All of one type, with different captures.
    let mk = |k: i64| move |x: i64| x * k;
    let mut fs = [mk(0); 5];
    for i in 0..5usize {
        fs[i] = mk(i as i64 + 1);
    }
    let mut t = 0;
    for i in 0..fs.len() {
        t = t * 10 + fs[i](1);
    }
    p(t);
    let mut sum = 0;
    let mut i = 0;
    while i < 3 {
        let mut add = |d: i64| {
            sum += d * i;
            sum
        };
        add(1);
        add(2);
        i += 1;
    }
    p(sum);
    nl();
    // Loops inside.
    let find = |v: &[i64], x: i64| -> i64 {
        let mut at = -1;
        for i in 0..v.len() {
            if v[i] == x {
                at = i as i64;
                break;
            }
            if v[i] < 0 {
                continue;
            }
        }
        at
    };
    p(find(&[4, -1, 6, 6], 6));
    p(find(&[4], 6));
    let grid = |n: i64| {
        let mut hits = 0;
        'rows: for a in 0..n {
            for b in 0..n {
                if a * b == 6 {
                    break 'rows;
                }
                if b > a {
                    continue 'rows;
                }
                hits += 1;
            }
        }
        hits
    };
    p(grid(3));
    p(grid(6));
    let log2 = |mut x: u64| {
        let mut n = 0;
        loop {
            x /= 2;
            if x == 0 {
                break n;
            }
            n += 1;
        }
    };
    p(log2(1000));
    nl();
    // The closure decides when the loop of the callee ends, the loop outside goes on.
    let mut out = 0;
    'outer: for a in 1..5usize {
        let n = repeat(|i| {
            out += 1;
            i < a
        });
        if n == 3 {
            break 'outer;
        }
    }
    p(out);
    let mut n = 0;
    while (|| n < 5)() {
        (|| n += 2)();
    }
    p(n);
    nl();
}
