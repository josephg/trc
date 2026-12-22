extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n >= 10 { dig(n / 10); } put(b'0' + (n % 10) as u8); }
fn pr(n: i64) { if n < 0 { put(b'-'); dig((n as u64).wrapping_neg()); } else { dig(n as u64); } put(b' '); }
fn pb(b: bool) { pr(b as i64); }
fn nl() { put(b'\n'); }
#[derive(Debug, Clone, Copy, PartialEq)]
enum Err1 { Bad(u8), End }
#[derive(Debug)]
enum Err2 { One(Err1), Two }
impl From<Err1> for Err2 { fn from(e: Err1) -> Err2 { Err2::One(e) } }
struct P<'a> { s: &'a [u8], i: usize }
impl<'a> P<'a> {
    fn peek(&self) -> Option<u8> { self.s.get(self.i).copied() }
    fn next(&mut self) -> Result<u8, Err1> { let c = self.peek().ok_or(Err1::End)?; self.i += 1; Ok(c) }
    fn num(&mut self) -> Result<i64, Err1> { let c = self.next()?; if c < b'0' || c > b'9' { return Err(Err1::Bad(c)); } let mut n = (c - b'0') as i64; while let Some(c @ b'0'..=b'9') = self.peek() { self.i += 1; n = n * 10 + (c - b'0') as i64; } Ok(n) }
    fn sum(&mut self) -> Result<i64, Err2> { let mut n = self.num()?; loop { match self.next() { Ok(b'+') => n += self.num()?, Ok(b'-') => n -= self.num()?, Ok(_) => return Err(Err2::Two), Err(Err1::End) => return Ok(n), Err(e) => return Err(e.into()) } } }
}
fn first(a: &[i32]) -> Option<i32> { let x = a.first()?; let y = a.get(1)?; Some(x + y) }
fn run(s: &str) { let mut p = P { s: s.as_bytes(), i: 0 }; match p.sum() { Ok(n) => pr(n), Err(Err2::One(Err1::Bad(c))) => { put(b'?'); put(c); } Err(Err2::One(Err1::End)) => put(b'E'), Err(Err2::Two) => put(b'2') } nl(); }
fn main() {
    run("12+30-2"); run("1+x"); run("7+"); run("7*2"); run("");
    pr(first(&[1, 2, 3]).unwrap_or(-1) as i64); pr(first(&[1]).unwrap_or(-1) as i64); nl();
    let f = |x: i32| -> Result<i32, Err1> { let y = if x > 0 { Ok(x) } else { Err(Err1::Bad(1)) }?; Ok(y + 1) };
    pb(f(1) == Ok(2)); pb(f(0) == Err(Err1::Bad(1))); pb(f(0).is_err()); nl();
    let o: Option<Option<u8>> = Some(None); pb(o == Some(None)); pb(o.is_some_and(|x| x.is_none())); pr(Some(3).map(|x| x + 1).unwrap() as i64); nl();
    let mut q = Some(5); pr(q.take().unwrap()); pb(q.is_none()); q = None; pr(q.unwrap_or_default()); nl();
}
