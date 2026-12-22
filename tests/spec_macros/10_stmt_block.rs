// `stmt` and `block` arguments.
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

macro_rules! run {
    ($($s:stmt;)*) => {
        $($s;)*
    };
}
macro_rules! loud {
    ($s:stmt) => {
        put(b'<');
        $s;
        put(b'>');
    };
}
macro_rules! value {
    ($b:block) => {
        $b
    };
}
macro_rules! repeat {
    ($n:expr, $b:block) => {
        for _ in 0..$n $b
    };
}
macro_rules! choose {
    ($c:expr, $a:block $b:block) => {
        if $c $a else $b
    };
}
macro_rules! function {
    ($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $b:block) => {
        fn $n($($a: $t),*) $(-> $r)? $b
    };
}
macro_rules! timed {
    ($b:block) => {{
        p(1);
        let r = $b;
        p(2);
        r
    }};
}
macro_rules! danger {
    ($b:block) => {
        unsafe { $b }
    };
}
function!(gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        return a;
    }
    gcd(b, a % b)
});
function!(line() { nl(); });
fn early(n: i64) -> i64 {
    let r = timed!({
        if n > 5 {
            return -n;
        }
        n * 2
    });
    r + 1
}
fn main() {
    run! {
        let a = 5;
        let mut b = a + 1;
        b += 1;
        p(a * b);
        if a > 3 { p(1) } else { p(2) };
    }
    p(a + b);
    line();
    loud!(let c = a * 2);
    p(c);
    loud!(p(c));
    loud!(while b > 0 { b -= 3; });
    p(b);
    line();
    p(value!({ let x = 3; x * x }) + 1);
    p(value!({ 4 }) - value!({ 1 }));
    repeat!(3, { put(b'r') });
    repeat!(value!({ 2 }), { put(b's'); });
    p(choose!(b < 0, { 10 } { 20 }) * 2);
    line();
    p(gcd(48, 36));
    p(early(3));
    p(early(9));
    let q = &a as *const i64;
    p(danger!({ *q + 1 }));
    line();
}
