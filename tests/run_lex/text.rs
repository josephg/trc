// Literals of all forms as macros use them.
macro_rules! s { ($($t:tt)*) => { stringify!($($t)*) } }
macro_rules! e { ($e:expr) => { stringify!($e) } }
macro_rules! l { ($l:literal) => { concat!("<", $l, ">") } }
extern "C" { fn putchar(c: i32) -> i32; }
fn p(s: &str) { let b = s.as_bytes(); let mut i = 0; while i < b.len() { unsafe { putchar(b[i] as i32); } i += 1; } unsafe { putchar(10); } }
fn main() {
    p(concat!(r"x\", "\r\n", 'c', 1.5, 2.0f32, 1e3, 7u8, true, "é\t\"", -3, 1_000, 0x1f));
    p(l!(r##"#"raw"#"##)); p(l!(-1.25)); p(l!('\''));
    p(s!(r"a" r#"b"# br"c" b"d\n" 'e' b'f' '\n' 1.0 1. 2.5e-3 0xff_u8 1_0)); p(s!(c"g" cr"h" 'life r#fn));
    p(e!(1.0 + 2.)); p(e!("a\u{62}")); p(s!(t.0.1 1..2 a.1.max));
}
