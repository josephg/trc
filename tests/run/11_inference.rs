// Local type inference: integer variables resolved by later use, fallback, expectations.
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
struct S {
    small: u8,
    big: u64,
}

fn take_u8(x: u8) -> i64 {
    x as i64
}
fn take_slice(x: &[u16]) -> i64 {
    x[0] as i64 + x.len() as i64
}
fn ret(flag: bool) -> u64 {
    let r = 7; // u64, from the return type
    if flag {
        r
    } else {
        r << 40
    }
}

fn main() {
    let a = 200; // u8 from the call below
    let b = 55;
    p(take_u8(a));
    p(take_u8(a + b));

    let mut acc = 0; // u64 from the field
    let s = S { small: 3, big: 1 << 35 };
    acc += s.big;
    acc += 1;
    p(acc as i64);
    p((s.small >> 1) as i64);

    let arr = [1, 2, 3]; // [u16; 3]
    p(take_slice(&arr));

    let idx = 1; // usize from indexing
    p(arr[idx] as i64);

    let later; // type and value both come later
    if acc > 5 {
        later = 9i16;
    } else {
        later = 1;
    }
    p(later as i64);
    nl();

    // Fallback to i32 (shift amount too), and literal-in-cast.
    let f = 1 << 20;
    p(f as i64);
    p(3000000000 as i64);
    p(!0 as i64);
    p(ret(true) as i64);
    p(ret(false) as i64);

    // Inference through tuples, blocks, if, match, loop.
    let (x, y) = (1, if acc == 0 { 2 } else { 3 });
    let z: i8 = x + y;
    p(z as i64);
    let w = match z {
        0 => 5,
        _ => loop {
            break 6;
        },
    };
    let v: u32 = w;
    p(v as i64);
    let mut last = 0;
    for i in 0..5 {
        last = i;
    }
    let l: u16 = last;
    p(l as i64);
    let c = 1u32;
    p((c + 2 * 3) as i64);
    let neg = -5;
    let n: i64 = neg;
    p(n);
    nl();
}
