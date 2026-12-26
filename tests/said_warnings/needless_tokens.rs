// options: --edition 2018
// Lints that see more tokens than a program needs: labels, braces, parentheses, semicolons, and old ranges.
pub fn lbl() { 'a: loop { break; } 'b: for _ in 0..1 { break 'b; } 'c: { let _ = 1; } '_d: while false {} }
pub fn semi() { ;; let _ = 1;;; { ; } if true { }; } pub struct K;
pub fn ell(c: char, d: u8) -> bool { match d { 0...9 => {} (10...11) => {} _ => {} } match c { '\\' | '\x00'...'\x1f' | '\x7f'...'\u{00ff}' => true, _ => false } }
extern "C" { pub fn printf(x: *const u8, ...) -> i32; }
macro_rules! ow { ($l:lifetime) => { $l: loop { break $l; } }; () => { 'z: loop { break; } } }
pub fn mac() { ow!('m); }
pub fn cl(v: &[u8]) { let _ = v.iter().map(|w| (w | 1)).count(); let _ = |a: u8| -> u8 { (a + 1) }; let _ = move || (1); let _ = |a: u8, b: u8| (a + b); let _ = |a: u8| (a, 1); let _ = |a: u8| (a + 1) as u16; let _ = |a: u8| (a + 1).count_ones(); let _ = || (); let _ = |a: u8| (a < 1) && true; let _ = |a: u8| ({ a } + 1); foo(|a| (a + 1)); let _ = || (S { a: 1 }); let _ = (|a: u8| (a + 1))(1); let _ = 1 | (2 + 3); let x = false || (true); let _ = x; match d() { 1 | 2 => {} _ => {} } }
fn d() -> u8 { 1 } pub struct S { pub a: u8 } fn foo(_: fn(u8) -> u8) {} fn foo2(_: fn(u8) -> u8, _: u8) {}
pub fn br(b: bool, mut v: Vec<u8>) -> u8 { if {b} {} while {!b} {} let _ = {b}; let _: [u8; {3}]; let _ = [0u8; {4}]; let _ = [0u8; {1 + 1}]; v.push({ 1 }); v.push({ let x = 1; x }); v.push({ *&2 }); for _ in {0..1} {} let y; y = {2}; let _ = y; let s = { 5u8 }; match {s} { _ => {} } if {s == 1} {} if { S { a: 1 }.a == 1 } {} let _ = v[{0}]; let _ = b && {b}; foo({ |x| x }); foo2({ |x| { x } }, 1); v.push({ v.len() as u8 }); let _ = Some({1}); return {3}; }
pub fn cmp(x: u8, y: u32) -> bool { x >= 0 && x < 0 || 0 <= y || y as usize >= 0 || (x + 1) >= 0 }

fn main() {}
