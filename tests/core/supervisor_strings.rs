use std::str::FromStr;
extern "C" { fn putchar(c: i32) -> i32; }
fn s(x: &str) { for b in x.bytes() { unsafe { putchar(b as i32); } } unsafe { putchar(10); } }
fn n(x: i128) { fn d(x: u128) { if x > 9 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } } if x < 0 { unsafe { putchar(45); } } d(x.unsigned_abs()); unsafe { putchar(32); } }
#[derive(Clone, Copy, PartialEq)] enum In { A, B(u16), C } #[derive(Clone, Copy)] enum Out { X(In, u32), Y, Z([u8; 9]), W(In) }
fn m(o: Out) -> i128 { match o { Out::X(In::A, k) => k as i128, Out::X(In::B(b), k) => b as i128 * 1000 + k as i128, Out::X(In::C, _) => -1, Out::Y => -2, Out::Z(a) => a[8] as i128, Out::W(In::B(3)) => -3, Out::W(In::C) => -4, Out::W(_) => -5 } }
fn main() {
    for o in [Out::X(In::A, 7), Out::X(In::B(5), 8), Out::X(In::C, 0), Out::Y, Out::Z([4; 9]), Out::W(In::B(3)), Out::W(In::C), Out::W(In::A), Out::W(In::B(9))] { n(m(o)); }
    let t = "  héllo, wörld; 42,-17,x9 ,  日本語 ";
    s(t.trim()); s(t.trim_start_matches(' ').trim_end()); n(t.len() as i128); n(t.chars().count() as i128); n(t.chars().rev().map(|c| c as u32 as i128).sum());
    for p in t.split(',') { s(p.trim()); match p.trim().parse::<i32>() { Ok(v) => n(v as i128), Err(_) => n(-999) } }
    for p in t.split_whitespace().rev() { s(p); } for p in "a\nb\r\n\nc".lines() { s(p); } for p in "a--b--c".rsplitn(2, "--") { s(p); } for p in "x1y22z".split(|c: char| c.is_ascii_digit()) { s(p); }
    n(t.find("wör").unwrap() as i128); n(t.rfind('l').unwrap() as i128); n(t.find("zz").map_or(-1, |x| x as i128)); let (a, b) = t.split_once(';').unwrap(); s(a); s(b); n(t.matches('l').count() as i128); for (i, c) in "aéz".char_indices() { n(i as i128); n(c.len_utf8() as i128); }
    n(t.starts_with("  h") as i128); s("abc".strip_prefix("a").unwrap()); n("abc".cmp("abd") as i128); n(t.is_char_boundary(4) as i128); n("ß".chars().next().unwrap().is_alphabetic() as i128); n('ß'.to_uppercase().count() as i128); n("Ab".eq_ignore_ascii_case("aB") as i128);
    n(u8::from_str("255").unwrap() as i128); n(u8::from_str("256").is_err() as i128); n(i128::from_str("-170141183460469231731687303715884105728").unwrap()); n(i64::from_str_radix("-7f", 16).unwrap() as i128); n("".parse::<u32>().is_err() as i128); n("+5".parse::<u32>().unwrap() as i128);
    n("true".parse::<bool>().unwrap() as i128);
    n(10i32.pow(9) as i128); n(7i32.rem_euclid(-3) as i128); n((-7i32).div_euclid(2) as i128); n(i32::MAX.wrapping_add(1) as i128); n(200u8.saturating_add(100) as i128); n(200u8.checked_add(100).is_none() as i128); n(5u8.overflowing_sub(6).0 as i128); n(0b1011u32.count_ones() as i128); n(1u64.leading_zeros() as i128); n(0x1234u16.swap_bytes() as i128); n(1000u32.isqrt() as i128); n(1000u32.ilog2() as i128); n(1000u32.ilog10() as i128); n(17u32.next_power_of_two() as i128); n(3u8.rotate_left(7) as i128); n(u32::from_le_bytes([1, 2, 3, 4]) as i128); n((-5i32).signum() as i128); n(10u32.abs_diff(15) as i128); n(u64::MAX.reverse_bits() as i128); n(2.5f64.to_bits() as i128); n((2.5f64).max(f64::NAN) as i128); n((-2.5f64).abs() as i128); n(3.99f64 as i32 as i128); n(f64::NAN as i32 as i128); n(1e20f64 as i32 as i128);
    s(std::str::from_utf8(&[104, 105]).unwrap()); n(std::str::from_utf8(&[104, 255]).unwrap_err().valid_up_to() as i128); n(char::from_digit(11, 16).unwrap() as i128); n('z'.to_digit(36).unwrap() as i128); n(char::from_u32(0xD800).is_none() as i128);
}
