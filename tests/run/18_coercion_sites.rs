// Array-to-slice coercion through block, if, match and loop tails (SPEC 6.3), also under `&`.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn say(n: u32) {
    if n > 9 {
        say(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn show(n: u32) {
    say(n);
    unsafe {
        putchar(10);
    }
}
fn sum(s: &[u8]) -> u32 {
    let mut t = 0u32;
    for i in 0..s.len() {
        t += s[i] as u32;
    }
    t * 10 + s.len() as u32
}
struct H<'a> {
    s: &'a [u8],
}
enum E<'a> {
    A(&'a [u8]),
    B { s: &'a [u8] },
}
static ST: [&[u8]; 2] = [&[1], &[2, 3]];
fn pick(c: bool) -> &'static [u8] {
    if c {
        &[1, 2]
    } else {
        match c {
            true => return &[5],
            _ => &[6, 7, 8],
        }
    }
}
fn main() {
    let c = sum(&[1]) == 11;
    let a = [7u8, 8];
    let m = [9u8, 1, 1];
    show(sum(pick(c)) + sum(pick(!c)) + sum(ST[1]));
    let s: &[u8] = &if c { [1, 2] } else { [3, 4] };
    show(sum(s));
    let s: &[u8] = &match a[0] {
        7 => [1u8, 2],
        _ => [5, 6],
    };
    show(sum(s));
    let s: &[u8] = &loop {
        break [1u8, 3];
    };
    show(sum(s));
    let s: &mut [u8] = &mut if c { [1, 2] } else { [3, 4] };
    s[0] = 9;
    show(sum(s));
    let s: &&[u8] = &{ &[1, 2] };
    show(sum(*s));
    let s: &[&[u8]] = &if c { [&[1, 2], &[3]] } else { [&[1], &[2]] };
    show(sum(s[0]));
    show(sum(&if c { [4, 4, 4] } else { [0; 3] }));
    let h = H {
        s: if c { &a } else { &m },
    };
    show(sum(h.s));
    let e = if c { E::A({ &a }) } else { E::B { s: { &m } } };
    match e {
        E::A(s) | E::B { s } => show(sum(s)),
    }
    let mut s: &[u8] = &[1];
    show(sum(s));
    s = loop {
        if a[1] == 8 {
            break &[1, 1, 1];
        }
        break &m;
    };
    show(sum(s));
    // Block expressions inside an `if` or `match` head.
    let s: &[u8] = &if { c } { [1, 5] } else { [2, 6] };
    show(sum(s));
    let x: u32 = if if c { c } else { !c } { 1i8 } else { 2 } as u32;
    show(x);
    let s: &[u8] = &match if c { a } else { [1, 2] } {
        _ if !c => [0u8],
        _ => [3],
    };
    show(sum(s));
}
