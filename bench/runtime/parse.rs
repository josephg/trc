//! Reads text byte by byte: a tokenizer and an evaluator of expressions, with Option and Result.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 1200000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}

#[derive(Clone, Copy, PartialEq)]
enum Tok { Num(u64), Name(u32), Op(u8), End }
enum Error { Unexpected, Unknown(u8) }
struct Lexer<'a> { text: &'a [u8], at: usize, tok: Tok }
fn digit(c: u8) -> bool { c >= b'0' && c <= b'9' }
fn letter(c: u8) -> bool { (c | 32) >= b'a' && (c | 32) <= b'z' || c == b'_' }
impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<u8> { if self.at < self.text.len() { Some(self.text[self.at]) } else { None } }
    fn advance(&mut self) -> Result<(), Error> {
        while let Some(b' ' | b'\n') = self.peek() { self.at += 1; }
        self.tok = match self.peek() {
            None => Tok::End,
            Some(c) if digit(c) => {
                let mut v = 0u64;
                while let Some(c) = self.peek() { if !digit(c) { break; } v = v.wrapping_mul(10).wrapping_add((c - b'0') as u64); self.at += 1; }
                Tok::Num(v)
            }
            Some(c) if letter(c) => {
                let mut h = 2166136261u32;
                while let Some(c) = self.peek() { if !letter(c) && !digit(c) { break; } h = (h ^ c as u32).wrapping_mul(16777619); self.at += 1; }
                Tok::Name(h)
            }
            Some(c) => match c { b'+' | b'-' | b'*' | b'(' | b')' | b';' => { self.at += 1; Tok::Op(c) } _ => return Err(Error::Unknown(c)) },
        };
        Ok(())
    }
    fn atom(&mut self) -> Result<u64, Error> {
        let v = match self.tok {
            Tok::Num(n) => n,
            Tok::Name(h) => h as u64,
            Tok::Op(b'(') => { self.advance()?; let v = self.sum()?; if self.tok != Tok::Op(b')') { return Err(Error::Unexpected); } v }
            _ => return Err(Error::Unexpected),
        };
        self.advance()?;
        Ok(v)
    }
    fn product(&mut self) -> Result<u64, Error> {
        let mut v = self.atom()?;
        while self.tok == Tok::Op(b'*') { self.advance()?; v = v.wrapping_mul(self.atom()?); }
        Ok(v)
    }
    fn sum(&mut self) -> Result<u64, Error> {
        let mut v = self.product()?;
        loop {
            match self.tok {
                Tok::Op(b'+') => { self.advance()?; v = v.wrapping_add(self.product()?); }
                Tok::Op(b'-') => { self.advance()?; v = v.wrapping_sub(self.product()?); }
                _ => return Ok(v),
            }
        }
    }
}
fn all(text: &[u8]) -> Result<u64, Error> {
    let mut l = Lexer { text, at: 0, tok: Tok::End };
    l.advance()?;
    let mut h = 0u64;
    while l.tok != Tok::End { h = h.wrapping_mul(31).wrapping_add(l.sum()?); if l.tok != Tok::Op(b';') { return Err(Error::Unexpected); } l.advance()?; }
    Ok(h)
}
fn main() {
    let n = size();
    let buf = slice(n + 64, b' ');
    let parts: [&[u8]; 6] = [b"count * (12 + offset3) - 7;\n", b"x+y*z;", b"(alpha_beta - 100200) * 3 + (a*(b+c));\n", b"1234567890 + 42;", b"   width * height * 4   ;\n", b"some_longer_name + 1;"];
    let mut r = Rng { s: 5555 };
    let mut at = 0;
    while at < n { let p = parts[(r.next() % 6) as usize]; if at + p.len() > n { break; } for c in p { buf[at] = *c; at += 1; } }
    let mut sum = 0u64;
    for i in 0..60 { match all(&buf[..at]) { Ok(v) => sum = sum.wrapping_add(v ^ i), Err(Error::Unexpected) => sum += 1, Err(Error::Unknown(c)) => sum += c as u64 } }
    show(sum);
}
