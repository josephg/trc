// Labels follow the same rule as locals: one in the macro does not catch the caller's `break`, and the reverse.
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

macro_rules! forever {
    ($b:expr) => {
        'a: loop {
            if false {
                break 'a;
            }
            $b;
        }
    };
}
macro_rules! until {
    ($c:expr, $b:block) => {
        'done: loop {
            loop {
                if $c {
                    break 'done;
                }
                $b
            }
        }
    };
}
macro_rules! stop {
    ($l:lifetime) => {
        break $l
    };
}
macro_rules! search {
    ($l:lifetime, $a:expr, $x:ident => $c:expr) => {{
        let mut r = -1;
        $l: for i in 0..$a.len() {
            let $x = $a[i];
            if $c {
                r = i as i64;
                break $l;
            }
        }
        r
    }};
}
macro_rules! breaking {
    ($n:expr) => {
        if $n > 2 {
            break;
        }
    };
}
fn main() {
    let mut n = 0;
    'a: for i in 0..5 {
        let mut k = 0;
        forever!({
            k += 1;
            n += 1;
            if k > i {
                // The loop around the call, not that in the macro.
                continue 'a;
            }
            if n > 12 {
                break 'a;
            }
        });
    }
    p(n);
    let mut m = 0;
    'done: loop {
        until!(m > 10, {
            m += 3;
            if m == 9 {
                break 'done;
            }
        });
        p(-1);
    }
    p(m);
    nl();
    let a = [3i64, 1, 4, 1, 5];
    p(search!('s, a, x => x == 4));
    p(search!('s, a, x => { if x == 1 { break 's; } x == 4 }));
    'outer: loop {
        loop {
            stop!('outer);
        }
    }
    // Without a label, the innermost loop where the text ends up.
    let mut c = 0;
    loop {
        c += 1;
        breaking!(c);
    }
    p(c);
    let mut d = 0;
    loop {
        d += 1;
        until!(d % 7 == 0, { d += 1; });
        if d > 20 {
            break;
        }
    }
    p(d);
    nl();
}
