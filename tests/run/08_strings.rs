// &str, byte strings, byte/char literals, escapes, raw parsing over bytes.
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
fn print(s: &str) {
    let b = s.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
}

fn eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn is_digit(c: u8) -> bool {
    c >= b'0' && c <= b'9'
}

// Recursive-descent arithmetic, no enums: exercises &[u8] + &mut usize.
fn atom(s: &[u8], pos: &mut usize) -> i64 {
    if s[*pos] == b'(' {
        *pos += 1;
        let v = expr(s, pos);
        *pos += 1;
        return v;
    }
    let mut v = 0;
    while *pos < s.len() && is_digit(s[*pos]) {
        v = v * 10 + (s[*pos] - b'0') as i64;
        *pos += 1;
    }
    v
}
fn term(s: &[u8], pos: &mut usize) -> i64 {
    let mut v = atom(s, pos);
    while *pos < s.len() && (s[*pos] == b'*' || s[*pos] == b'/') {
        let op = s[*pos];
        *pos += 1;
        let r = atom(s, pos);
        v = if op == b'*' { v * r } else { v / r };
    }
    v
}
fn expr(s: &[u8], pos: &mut usize) -> i64 {
    let mut v = term(s, pos);
    while *pos < s.len() && (s[*pos] == b'+' || s[*pos] == b'-') {
        let op = s[*pos];
        *pos += 1;
        let r = term(s, pos);
        v = if op == b'+' { v + r } else { v - r };
    }
    v
}
fn eval(s: &str) -> i64 {
    let mut pos = 0;
    expr(s.as_bytes(), &mut pos)
}

fn name(n: u32) -> &'static str {
    match n {
        0 => "zero",
        1 => "one",
        _ => "many",
    }
}

fn main() {
    print("hello, world\n");
    print("tab\there \"quoted\" back\\slash \x41\u{42} caf\u{e9} \u{1F600} é\n");
    print("");
    p("é".len() as i64);
    p("".len() as i64);
    p("a\0b".len() as i64);
    nl();
    let raw = b"bytes\xff\n";
    p(raw.len() as i64);
    p(raw[5] as i64);
    p(b'\\' as i64);
    p(b'\'' as i64);
    p('\'' as i64);
    p('\n' as i64);
    nl();
    p(eq(b"abc", b"abc") as i64);
    p(eq(b"abc", b"abd") as i64);
    p(eq("abc".as_bytes(), b"ab") as i64);
    nl();
    p(eval("1+2*3"));
    p(eval("(1+2)*3-100/7"));
    p(eval("((((7))))*(2+(3*4))"));
    nl();
    for i in 0..3 {
        print(name(i));
        put(b' ');
    }
    nl();
}
