extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: i64) { if n < 0 { unsafe { putchar(45); } return num(-n); } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn out(n: i64) { num(n); unsafe { putchar(32); } }
struct D(i64); impl Drop for D { fn drop(&mut self) { unsafe { putchar(126); } out(self.0); } }
#[derive(PartialEq, Eq, Clone, Copy)] enum Op { Add, Sub, Lit(u8) } #[derive(PartialEq, Eq)] struct Pt { x: i32, y: i32 }
const ORIGIN: Pt = Pt { x: 0, y: 0 }; const HELLO: &str = "hello"; const LIT5: Op = Op::Lit(5);
fn sl(s: &[i64]) -> i64 { match s { [] => 0, [x] => *x, [a, .., b] if a == b => a * 100, [first, mid @ .., last] => first * 1000 + mid.len() as i64 * 10 + last } }
fn sum(s: &[i64]) -> i64 { if let [h, t @ ..] = s { h + sum(t) } else { 0 } }
fn st(s: &str) -> i64 { match s { HELLO | "hi" => 1, "" => 2, x if x.len() > 3 => 3, _ => 4 } }
fn rg(c: char, n: i8) -> i64 { (match c { 'a'..='f' => 10, 'A'.. => 20, _ => 30 }) + match n { i8::MIN..=-1 => 1, 0 => 2, 1.. => 3 } }
fn nest(v: &Option<Result<(u8, Op), &[u8]>>) -> i64 { match v { Some(Ok((n @ (1 | 3 | 5..=9), LIT5 | Op::Add))) => *n as i64, Some(Ok((_, Op::Lit(k)))) => 100 + *k as i64, Some(Ok(_)) => 200, Some(Err([b'x', rest @ ..])) => 300 + rest.len() as i64, Some(Err(_)) => 400, None => 500 } }
fn main() {
    for s in [&[][..], &[7], &[4, 9, 4], &[1, 2, 3, 5]].iter() { out(sl(*s)); } out(sum(&[1, 2, 3, 4])); for s in ["hello", "hi", "", "long one", "abc"].iter() { out(st(*s)); }
    out(rg('c', -5)); out(rg('Z', 0)); out(rg('1', 127)); out(rg('é', 1)); unsafe { putchar(10); }
    out(nest(&Some(Ok((3, LIT5))))); out(nest(&Some(Ok((4, LIT5))))); out(nest(&Some(Ok((7, Op::Sub))))); out(nest(&Some(Err(b"xyz")))); out(nest(&Some(Err(b"")))); out(nest(&None));
    out(match (Pt { x: 0, y: 0 }) { ORIGIN => 1, Pt { x, .. } => x as i64 }); out(match &&(1i64, (2i64, 3i64)) { (a, (.., b)) => a * 10 + b }); let [a, .., z] = [1i64, 2, 3, 4]; out(a + z);
    { let arr = [D(1), D(2), D(3), D(4)]; let [_, x, .., y] = arr; out(x.0 + y.0); } unsafe { putchar(10); }
    { let t = (D(5), D(6), D(7)); match t { (a, ref b, _) if a.0 > 9 => out(b.0), (_, b, ..) => out(b.0) } out(0); }
    let mut o = Some((1i64, [2i64, 3])); if let Some((ref mut p, [q, r])) = o { *p += 10; out(q + r); } if let Some((p, [_, r])) = &mut o { *r += *p; } let Some((p, [.., r])) = o else { return }; out(p); out(r); unsafe { putchar(10); }
}
