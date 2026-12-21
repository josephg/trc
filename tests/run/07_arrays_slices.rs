// Arrays, slices, sub-slicing, bounds-checked indexing, 2D arrays.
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
fn sum(xs: &[i32]) -> i64 {
    let mut t = 0;
    for i in 0..xs.len() {
        t += xs[i] as i64;
    }
    t
}

fn fill(xs: &mut [i32], v: i32) {
    let mut i = 0;
    while i < xs.len() {
        xs[i] = v + i as i32;
        i += 1;
    }
}

fn sort(xs: &mut [i32]) {
    let n = xs.len();
    if n < 2 {
        return;
    }
    let pivot = xs[n / 2];
    let mut i = 0;
    let mut j = n - 1;
    loop {
        while xs[i] < pivot {
            i += 1;
        }
        while xs[j] > pivot {
            j -= 1;
        }
        if i >= j {
            break;
        }
        let t = xs[i];
        xs[i] = xs[j];
        xs[j] = t;
        i += 1;
        j -= 1;
    }
    sort(&mut xs[..i]);
    sort(&mut xs[i..]);
}

fn show(xs: &[i32]) {
    for i in 0..xs.len() {
        p(xs[i] as i64);
    }
    nl();
}

fn by_value(mut a: [i32; 3]) -> [i32; 3] {
    a[0] = 100;
    a
}

fn main() {
    let mut a = [5, 3, 9, 1, 7, 3, 8, 2, 6, 4];
    p(sum(&a));
    p(sum(&a[2..5]));
    p(sum(&a[..3]) + sum(&a[7..]) + sum(&a[..]));
    p(sum(&a[10..]));
    p(a[1..=4].len() as i64);
    nl();
    sort(&mut a);
    show(&a);
    fill(&mut a[3..6], -1);
    show(&a);

    let b = [1, 2, 3];
    let c = by_value(b);
    p(b[0] as i64);
    p(c[0] as i64);
    p(by_value(c)[2] as i64);
    let zeros = [0u8; 300];
    p(zeros[299] as i64 + zeros.len() as i64);
    nl();

    let mut m = [[0i32; 4]; 3];
    for i in 0..3 {
        for j in 0..4 {
            m[i][j] = (i * 10 + j) as i32;
        }
    }
    let row = m[1];
    m[1][2] = -1;
    show(&row);
    show(&m[1]);
    m[0] = m[2];
    show(&m[0]);

    let s: &[i32] = &m[2];
    let t = &s[1..3];
    let u = &t[1..];
    p(u[0] as i64);
    p(u.len() as i64);
    let empty: [i64; 0] = [];
    p(empty.len() as i64);
    nl();
}
