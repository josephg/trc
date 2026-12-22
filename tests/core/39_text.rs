// `str`, `char`, `slice` and `ascii`, which are files of the real core.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(s: &str) { for b in s.bytes() { unsafe { putchar(b as i32); } } unsafe { putchar(10); } }
fn n(x: i64) { unsafe { if x < 0 { putchar(45); } let mut n = x.unsigned_abs(); let mut d = 1; while n / d > 9 { d *= 10; } while d > 0 { putchar(48 + (n / d) as i32); n %= d; d /= 10; } putchar(10); } }
fn main() {
    let s = "Grüße, 世界! a,b,,c";
    p(s); n(s.len() as i64); n(s.chars().count() as i64);
    for c in s.chars() { n(c as i64); }
    for (i, c) in s.char_indices().rev() { n(i as i64); if c.is_alphabetic() { p("alpha"); } }
    for x in s.split(',') { p(x); } for x in s.rsplitn(2, ",") { p(x); }
    p(&s[8..]); p(s.trim_start_matches("Gr")); p("  x y \t".trim());
    n(s.find('世').unwrap() as i64); n(s.find("a,b").unwrap() as i64); n(s.rfind(|c: char| c == ',').unwrap() as i64);
    for l in "a\r\nb\n\nc".lines() { p(l); } for w in " one  two\u{3000}three ".split_whitespace() { p(w); }
    n("-129".parse::<i32>().unwrap() as i64); assert!("-129".parse::<i8>().is_err()); n(u8::from_str_radix("fF", 16).unwrap() as i64); assert!("tru".parse::<bool>().is_err()); assert!("x".parse::<char>() == Ok('x'));
    assert!(std::str::from_utf8(&[0xff, 1]).is_err()); p(std::str::from_utf8(&[65, 66]).unwrap());
    assert!('ß'.is_lowercase() && 'ß'.to_uppercase().count() == 2); n('Z'.to_ascii_lowercase() as i64); n('7'.to_digit(10).unwrap() as i64);
    let mut v = [5, 3, 9, 1]; v[1..3].copy_from_slice(&[7, 8]); for w in v.windows(2) { n((w[0] + w[1]) as i64); } for c in v.chunks(3) { n(c.len() as i64); }
    n(match [1, 4, 6, 9].binary_search(&6) { Ok(i) => i as i64, Err(i) => -(i as i64) }); v.rotate_left(1); n(v[0] as i64); assert!(v.starts_with(&[7]) && v.split_at(1).1.len() == 3);
    p(match "k=v=w".split_once('=') { Some((_, b)) => b, None => "" });
}
