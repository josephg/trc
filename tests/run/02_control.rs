// if/else, while, loop, for, break with value, labels, short-circuit, block values.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
fn noisy(tag: i64, result: bool) -> bool {
    p(tag);
    result
}

fn collatz(mut n: u64) -> u32 {
    let mut steps = 0;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    steps
}

fn classify(n: i32) -> i32 {
    if n < 0 {
        return -1;
    } else if n == 0 {
        0
    } else if n < 10 {
        1
    } else {
        let digits = {
            let mut m = n;
            let mut d = 0;
            loop {
                m /= 10;
                d += 1;
                if m == 0 {
                    break d;
                }
            }
        };
        digits * 100
    }
}

fn find_pair(target: i32) -> i32 {
    let mut found = -1;
    'outer: for a in 1..20 {
        for b in a..20 {
            if a * b > target {
                continue 'outer;
            }
            if a * b == target && a != 1 {
                found = a * 100 + b;
                break 'outer;
            }
        }
    }
    found
}

fn labelled_value() -> i64 {
    let mut i = 0;
    'a: loop {
        loop {
            i += 1;
            if i == 8 {
                break 'a i * 6;
            }
            if i % 3 == 0 {
                break;
            }
        }
        i += 1;
    }
}

fn diverge(n: i32) -> i32 {
    let v: i32 = if n > 3 { n } else { return 99 };
    v + 1
}

fn main() {
    if noisy(1, false) && noisy(2, true) {
        p(-1);
    }
    if noisy(3, true) || noisy(4, true) {
        p(5);
    }
    if !(noisy(6, true) && noisy(7, false)) || noisy(8, true) {
        p(9);
    }
    nl();

    p(collatz(27) as i64);
    p(classify(-5) as i64);
    p(classify(0) as i64);
    p(classify(7) as i64);
    p(classify(12345) as i64);
    p(find_pair(91) as i64);
    p(find_pair(17) as i64);
    p(labelled_value());
    p(diverge(3) as i64);
    p(diverge(4) as i64);
    nl();

    let mut sum = 0i64;
    for i in 0..10 {
        if i == 3 {
            continue;
        }
        sum += i;
    }
    p(sum);
    for i in 5..5 {
        p(i);
    }
    for i in 5..2 {
        p(i);
    }
    for i in 250..=255u8 {
        // inclusive range up to the type's maximum must terminate
        p(i as i64);
    }
    nl();

    // Bounds are evaluated once; assigning to the loop variable is local to the iteration.
    let mut hi = 3;
    for mut i in 0..hi {
        hi = 100;
        i += 10;
        p(i);
    }
    p(hi);
    nl();

    let x = 5;
    let x = x * 2;
    {
        let x = x + 1;
        p(x);
    }
    p(x);
    let unit = ();
    let y = {
        unit;
        x + 1
    };
    p(y);
    while true {
        break;
    }
    // Block-like expression statements end at `}`: next line is a separate statement.
    if x == 10 {
        p(1)
    } else {
        p(2)
    }
    -x;
    nl();
}
