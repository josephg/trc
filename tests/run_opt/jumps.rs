// flags: -O -C debug-assertions=on
// Jumps that lead to a test whose outcome is known go on at once: with what was set on the way, around loops, through references that are never null.
#[derive(Clone, Copy, PartialEq, Debug)] enum T { A(u8), B, C(u32) }
fn opt<'a>(a: &'a [u32], i: usize) -> Option<&'a u32> { if i < a.len() { Some(&a[i]) } else { None } }
fn deep<'a>(x: Option<&'a u32>, y: Option<&'a u32>) -> Option<Option<(&'a u32, &'a u32)>> { let x = x?; Some(match y { Some(y) if *y != 2 => Some((x, y)), _ => None }) }
fn pass<'a>(s: &(Option<&'a u32>, u32)) -> u32 { let t = *s; let u = t; match u.0 { None => u.1, Some(p) => *p + t.1 } }
fn digit(c: u8) -> bool { c >= b'0' && c <= b'9' }
fn word(c: u8) -> bool { !(c == b' ' || c == b'\n') && !digit(c) }
fn scan(s: &[u8]) -> (u32, u32, u32) { let (mut n, mut w, mut i) = (0, 0, 0); let mut sum = 0u32; while i < s.len() { if digit(s[i]) { n += 1; while i < s.len() && digit(s[i]) { sum = sum * 10 + (s[i] - b'0') as u32; i += 1; } } else if word(s[i]) { w += 1; while i < s.len() && word(s[i]) { i += 1; } } else { i += 1; } } (n, w, sum) }
fn tag(k: u32) -> T { let t = if k % 3 == 0 { T::A(k as u8) } else if k % 3 == 1 { T::B } else { T::C(k) }; let u = match t { T::A(x) if x > 4 => T::B, T::C(x) => T::A(x as u8 + 1), o => o }; if u == T::B { T::C(0) } else { u } }
fn out(a: &[[u32; 3]; 3]) -> u32 { let mut n = 0; 'o: for r in a { for x in r { if *x == 0 { continue 'o; } if *x == 9 { break 'o; } n += x; } n += 100; } n }
fn float(x: f64, y: f64) -> u32 { let a = !(x < y); let b = x < y || y < x; (if a { 1 } else { 2 }) + (if b { 10 } else { 20 }) + if !(a && !b) { 100 } else { 200 } }
fn main() {
    let a = [1, 2, 3]; let mut t = 0;
    for i in 0..5 { for j in 0..5 { t = t * 3 % 100003 + match deep(opt(&a, i), opt(&a, j)) { None => 1, Some(None) => 2, Some(Some((x, y))) => x * 10 + y }; } }
    println!("{t} {} {}", pass(&(None, 7)), pass(&(Some(&a[1]), 7)));
    println!("{:?} {:?}", scan(b"ab 12 c\n345x 6"), scan(b"")); for k in 0..9 { print!("{:?} ", tag(k)); }
    println!("\n{} {}", out(&[[1, 2, 3], [4, 0, 5], [6, 7, 8]]), out(&[[1, 1, 1], [2, 9, 2], [3, 3, 3]]));
    println!("{} {} {} {}", float(1.0, 2.0), float(2.0, 1.0), float(1.0, 1.0), float(f64::NAN, 1.0));
}
