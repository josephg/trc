extern "C" { fn putchar(c: i32) -> i32; }
fn b(s: &[u8]) { let mut i = 0; while i < s.len() { let h = |d: u8| unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); }; h(s[i] >> 4); h(s[i] & 15); i += 1; } unsafe { putchar(10); } }
fn p(s: &str) { b(s.as_bytes()); }
fn n(x: u32) { let l = [(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8, x as u8]; b(&l); }

fn main() {
    p("a\n\r\t\\\0\'\"z"); p("\x41\x7f\u{41}\u{e9}\u{1F600}\u{1_f6_00}\u{10ffff}é漢😀");
    p("one \
       two \

       three"); p("multi
line"); b(b"\x00\xff\n\r\t\\\0\'\" \
      x"); b(b"a
b");
    p(r"a\n\"); p(r#"a"b\"#); p(r##"a"#b"##); p(r###""##"###); b(br"\x41"); p(r##"é"##); p(r""); p(""); p(r#""#);
    n('a' as u32); n('\'' as u32); n('"' as u32); n('\\' as u32); n('\x7f' as u32); n('\u{7f_ff}' as u32); n('é' as u32); n('😀' as u32); n(b'a' as u32); n(b'\xff' as u32); n(b'\'' as u32); n(b'"' as u32); n('\u{0}' as u32);
}
