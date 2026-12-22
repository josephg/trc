// Many arguments, aggregates by value and returned, recursion, mixed widths, extern calls.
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
extern "C" {
    fn abs(x: i32) -> i32;
    fn llabs(x: i64) -> i64;
}

#[derive(Clone, Copy)]
struct Small {
    a: u8,
    b: u16,
}
#[derive(Clone, Copy)]
struct Two {
    a: i64,
    b: i64,
}
#[derive(Clone, Copy)]
struct Big {
    v: [i64; 6],
    tag: u8,
}
struct Unit;

fn many(a: i8, b: u8, c: i16, d: u16, e: i32, f: u32, g: i64, h: u64, i: i8, j: u8, k: i64, l: bool) -> i64 {
    let mut t = a as i64 + b as i64 * 2 + c as i64 * 3 + d as i64 * 4 + e as i64 * 5;
    t += f as i64 * 6 + g * 7 + h as i64 * 8 + i as i64 * 9 + j as i64 * 10 + k * 11;
    if l {
        t
    } else {
        -t
    }
}

fn mix(s: Small, t: Two, b: Big, _u: Unit, n: i32, s2: Small, t2: Two) -> Big {
    let mut r = b;
    r.v[0] += s.a as i64 + s.b as i64;
    r.v[1] += t.a * t.b;
    r.v[2] += n as i64;
    r.v[3] += s2.b as i64 - s2.a as i64;
    r.v[4] = t2.a - t2.b;
    r.tag = r.tag.wrapping_add(1);
    r
}

fn show(b: &Big) {
    for i in 0..6 {
        p(b.v[i]);
    }
    p(b.tag as i64);
    nl();
}

fn swap(t: Two) -> Two {
    Two { a: t.b, b: t.a }
}
fn small(n: u8) -> Small {
    Small { a: n, b: n as u16 * 256 }
}

fn ack(m: u64, n: u64) -> u64 {
    if m == 0 {
        n + 1
    } else if n == 0 {
        ack(m - 1, 1)
    } else {
        ack(m - 1, ack(m, n - 1))
    }
}
fn is_even(n: u32) -> bool {
    if n == 0 { true } else { is_odd(n - 1) }
}
fn is_odd(n: u32) -> bool {
    if n == 0 { false } else { is_even(n - 1) }
}
fn fib(n: u32) -> u64 {
    if n < 2 { n as u64 } else { fib(n - 1) + fib(n - 2) }
}

fn pressure(a: i64) -> i64 {
    // More simultaneously live values than registers.
    let b = a + 1; let c = b + 1; let d = c + 1; let e = d + 1; let f = e + 1; let g = f + 1;
    let h = g + 1; let i = h + 1; let j = i + 1; let k = j + 1; let l = k + 1; let m = l + 1;
    let n = m + 1; let o = n + 1; let q = o + 1; let r = q + 1; let s = r + 1; let t = s + 1;
    let u = t + 1; let v = u + 1; let w = v + 1; let x = w + 1; let y = x + 1; let z = y + 1;
    let mid = fib(5) as i64;
    let deep = a + (b * (c + (d * (e + (f * (g + (h - (i * (j + (k - (l * (m + mid))))))))))));
    deep + a + b + c + d + e + f + g + h + i + j + k + l + m + n + o + q + r + s + t + u + v + w + x + y + z
}

fn main() {
    p(many(-1, 255, -300, 65535, -70000, 4000000000, -5, 6, -7, 8, 9, true));
    p(many(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, false));
    nl();
    let b = Big { v: [1, 2, 3, 4, 5, 6], tag: 255 };
    let r = mix(small(3), Two { a: 6, b: 7 }, b, Unit, -9, small(2), swap(Two { a: 1, b: 50 }));
    show(&r);
    show(&b);
    p(swap(swap(Two { a: 1, b: 2 })).a);
    p(ack(2, 9) as i64);
    p(is_even(1001) as i64);
    p(fib(20) as i64);
    p(pressure(1));
    unsafe {
        p(abs(-17) as i64);
        p(llabs(-1 << 40));
    }
    nl();
}
