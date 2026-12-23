//! A parser that makes a tree: tokens in a `Vec`, `Box` for the operands, `Vec` for arguments; evaluated, simplified, printed and dropped.
static mut SIZE: usize = 60000;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// A small random generator (xorshift).
struct Rng { s: u64 }
impl Rng { fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s } }
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
enum Token { Num(u64), Name(Vec<u8>), Op(u8), Open, Close, Comma }

#[derive(Clone, Debug, PartialEq)]
enum Expr { Num(u64), Var(Vec<u8>), Bin(u8, Box<Expr>, Box<Expr>), Neg(Box<Expr>), Call(Vec<u8>, Vec<Expr>) }

#[derive(Debug)]
enum Error { End, Unexpected(Token) }

fn tokens(text: &[u8]) -> Vec<Token> {
    let (mut out, mut i) = (vec![], 0);
    while i < text.len() {
        let from = i;
        match text[i] {
            b' ' => { i += 1; }
            b'0'..=b'9' => { let mut n = 0u64; while i < text.len() && text[i].is_ascii_digit() { n = n.wrapping_mul(10) + (text[i] - b'0') as u64; i += 1; } out.push(Token::Num(n)); }
            b'a'..=b'z' => { while i < text.len() && text[i].is_ascii_lowercase() { i += 1; } out.push(Token::Name(text[from..i].to_vec())); }
            c => { i += 1; out.push(match c { b'(' => Token::Open, b')' => Token::Close, b',' => Token::Comma, _ => Token::Op(c) }); }
        }
    }
    out
}
struct Parser { tokens: Vec<Token>, at: usize }
impl Parser {
    fn peek(&self) -> Option<&Token> { self.tokens.get(self.at) }
    fn next(&mut self) -> Result<Token, Error> { let t = self.peek().cloned().ok_or(Error::End)?; self.at += 1; Ok(t) }
    fn expr(&mut self, min: u8) -> Result<Expr, Error> {
        let mut left = match self.next()? {
            Token::Num(n) => Expr::Num(n),
            Token::Op(b'-') => Expr::Neg(Box::new(self.expr(9)?)),
            Token::Open => { let e = self.expr(0)?; match self.next()? { Token::Close => e, t => return Err(Error::Unexpected(t)) } }
            Token::Name(n) if self.peek() == Some(&Token::Open) => {
                self.at += 1;
                let mut args = vec![];
                loop { args.push(self.expr(0)?); match self.next()? { Token::Comma => {} Token::Close => break, t => return Err(Error::Unexpected(t)) } }
                Expr::Call(n, args)
            }
            Token::Name(n) => Expr::Var(n),
            t => return Err(Error::Unexpected(t)),
        };
        while let Some(Token::Op(o)) = self.peek() {
            let o = *o;
            let p = match o { b'+' | b'-' => 1, _ => 2 };
            if p <= min { break; }
            self.at += 1;
            left = Expr::Bin(o, Box::new(left), Box::new(self.expr(p)?));
        }
        Ok(left)
    }
}
impl Expr {
    fn eval(&self, vars: &[(Vec<u8>, u64)]) -> u64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Var(v) => vars.iter().find(|x| x.0 == *v).map_or(1, |x| x.1),
            Expr::Neg(e) => e.eval(vars).wrapping_neg(),
            Expr::Bin(o, a, b) => { let (a, b) = (a.eval(vars), b.eval(vars)); match o { b'+' => a.wrapping_add(b), b'-' => a.wrapping_sub(b), b'*' => a.wrapping_mul(b), _ => a / (b | 1) } }
            Expr::Call(f, l) => { let l: Vec<u64> = l.iter().map(|e| e.eval(vars)).collect(); if f.len() % 2 == 0 { l.iter().copied().max().unwrap_or(0) } else { l.iter().fold(0, |a, b| a ^ b) } }
        }
    }
    fn simple(self) -> Expr {
        match self {
            Expr::Bin(o, a, b) => match (o, a.simple(), b.simple()) {
                (b'+', Expr::Num(a), Expr::Num(b)) => Expr::Num(a.wrapping_add(b)),
                (b'*', Expr::Num(1), e) | (b'*' | b'/', e, Expr::Num(1)) | (b'+', Expr::Num(0), e) => e,
                (o, a, b) => Expr::Bin(o, Box::new(a), Box::new(b)),
            },
            Expr::Neg(e) => match e.simple() { Expr::Neg(e) => *e, e => Expr::Neg(Box::new(e)) },
            Expr::Call(f, l) => Expr::Call(f, l.into_iter().map(Expr::simple).collect()),
            e => e,
        }
    }
}
struct Name<'a>(&'a [u8]);
impl fmt::Display for Name<'_> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { for c in self.0 { write!(f, "{}", *c as char)?; } Ok(()) } }
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{n}"), Expr::Var(v) => write!(f, "{}", Name(v)), Expr::Neg(e) => write!(f, "-{e}"), Expr::Bin(o, a, b) => write!(f, "({a} {} {b})", *o as char),
            Expr::Call(n, l) => { write!(f, "{}(", Name(n))?; for (i, e) in l.iter().enumerate() { if i > 0 { f.write_str(", ")?; } write!(f, "{e}")?; } f.write_str(")") }
        }
    }
}
struct Text(Vec<u8>);
impl fmt::Write for Text { fn write_str(&mut self, s: &str) -> fmt::Result { self.0.extend_from_slice(s.as_bytes()); Ok(()) } }
fn main() {
    use std::fmt::Write;
    let n = size();
    let mut r = Rng { s: 2024 };
    let parts: [&[u8]; 6] = [b"a * (12 + offset) - 7", b"max(x, y * z, 1 * (b + 0))", b"(alpha - 100200) * 3 + (a*(b+c))", b"- - total + 1 * 42", b"width * height * 4 / f(1, g(2, h(3)), 4)", b"some + 1 + 2 + 3 * (4 + 5)"];
    let vars: Vec<(Vec<u8>, u64)> = [&b"a"[..], b"b", b"x", b"width", b"total"].iter().map(|n| (n.to_vec(), r.next() % 1000)).collect();
    let (mut sum, mut len, mut bad) = (0u64, 0, 0);
    for i in 0..n {
        let mut text = vec![];
        for k in 0..1 + r.next() % 3 { if k > 0 { text.extend(b" + "); } text.extend_from_slice(parts[(r.next() % 6) as usize]); }
        if i % 50 == 0 { text.pop(); }
        match (Parser { tokens: tokens(&text), at: 0 }).expr(0) {
            Ok(e) => { let v = e.eval(&vars); let s = e.clone().simple(); if s.eval(&vars) != v { bad += 1; } let mut t = Text(vec![]); let _ = write!(t, "{s}"); len += t.0.len(); sum = sum.wrapping_mul(7) ^ v; }
            Err(Error::End) => bad += 1000,
            Err(Error::Unexpected(t)) => { if t == Token::Comma { bad += 1; } }
        }
    }
    println!("{sum} {len} {bad}");
}
