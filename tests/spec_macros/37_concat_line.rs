// `concat!`, `line!`, `column!`, `file!`, `module_path!`, `cfg!`, also inside each other and passed through macros.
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
// Prints a text, a bar and a space.
fn s(t: &str) {
    let b = t.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
    put(b'|');
    put(b' ');
}

macro_rules! here {
    () => {
        line!() as i64
    };
}
macro_rules! labelled {
    ($n:ident, $v:literal) => {
        concat!(stringify!($n), "=", $v)
    };
}
macro_rules! line_of {
    ($e:expr) => {
        $e as i64
    };
}
mod inner {
    pub mod deep {
        pub fn path() -> &'static str {
            module_path!()
        }
    }
    pub fn tail() -> &'static str {
        concat!(module_path!(), "::", "x")
    }
}
// What follows the crate's name.
fn after_crate(t: &str) {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] != b':' {
        i += 1;
    }
    while i < b.len() {
        put(b[i]);
        i += 1;
    }
    put(b' ');
}
const TEXT: &str = concat!("a", 1, 'c', true, -5, 2u8, "");
static LINE: u32 = line!();
fn main() {
    s(TEXT);
    s(concat!());
    s(concat!("x\n", '\t', "é", '"'));
    s(concat!(0x10, 1_000));
    s(concat!(concat!("in", "ner"), stringify!(a)));
    s(labelled!(size, 10));
    p(concat!("ab", "cd",).len() as i64);
    nl();
    let first = line!();
    let second = line!();
    p((second - first) as i64);
    p(LINE as i64 - first as i64);
    // The line of the outermost call.
    p(here!() - first as i64);
    p({
        here!()
    } - first as i64);
    p(line_of!(line!()) - first as i64);
    p(line_of!(
        line!()
    ) - first as i64);
    p(column!() as i64);
    let c = column!(); p(c as i64);
    nl();
    after_crate(inner::deep::path());
    after_crate(inner::tail());
    let f = file!().as_bytes();
    p((f.len() > 3 && f[f.len() - 3] == b'.' && f[f.len() - 1] == b's') as i64);
    nl();
    p(cfg!(debug_assertions) as i64);
    p(cfg!(not(debug_assertions)) as i64);
    p((cfg!(unix) && !cfg!(windows)) as i64);
    p(cfg!(all(unix, target_pointer_width = "64")) as i64);
    p(cfg!(any(windows, target_os = "none")) as i64);
    p(cfg!(all()) as i64 * 10 + cfg!(any()) as i64);
    p(cfg!(no_such_thing) as i64);
    p(if cfg!(target_endian = "little") { 1 } else { 0 });
    nl();
}
