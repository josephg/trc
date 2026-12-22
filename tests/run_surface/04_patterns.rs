// Slice patterns, `..` anywhere, ranges, text and constants in patterns.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n > 9 { dig(n / 10); } w(48 + (n % 10) as u8); }
trait Pr { fn p(&self); }
impl Pr for i32 { fn p(&self) { if *self < 0 { w(b'-'); dig(-(*self as i64) as u64); } else { dig(*self as u64); } w(b' '); } }
impl Pr for u8 { fn p(&self) { dig(*self as u64); w(b' '); } }
impl Pr for usize { fn p(&self) { dig(*self as u64); w(b' '); } }
impl Pr for bool { fn p(&self) { (*self as i32).p(); } }
impl Pr for char { fn p(&self) { (*self as i32).p(); } }
enum Option<T> { Some(T), None } use Option::*;
impl<T: Copy> Copy for Option<T> {} impl<T: Copy> Clone for Option<T> { fn clone(&self) -> Self { *self } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { { w(100); (self.0).p(); w(10); } } }
#[derive(Clone, Copy)]
enum Op { Add(i32, i32), Neg { v: i32 }, Nop }
const FIVE: i32 = 5;
const NAME: &str = "bob";
const PAIR: (i32, char) = (3, 'x');
const ARR: [u8; 3] = [1, 2, 3];
const BYTES: &[u8] = b"ab";
const RR: &&i32 = &&7;
const LO: u8 = 10;
trait HasK { const K: u8; }
struct Q;
impl HasK for Q { const K: u8 = 42; }
struct T3(i32, bool, char, u8);

fn sl(s: &[i32]) -> i32 {
    match s {
        [] => 0,
        [x] => *x,
        [a, b] => *a * 10 + *b,
        [first, .., last] => *first * 100 + *last,
    }
}
fn rest(s: &[i32]) -> i32 { match s { [] => 0, [x, r @ ..] => *x + 2 * rest(r) } }
fn tail(s: &[i32]) -> usize { match s { [r @ .., 0] => r.len(), [1, m @ .., 9] => 100 + m.len(), _ => 1000 } }
fn len3(s: &[u8]) -> bool { matches3(s) }
fn matches3(s: &[u8]) -> bool { match s { [b'a'..=b'z', _, b'0'..=b'9'] => true, _ => false } }
fn muts(s: &mut [i32]) { if let [a, .., b] = s { *a += 1; *b += 2; } if let [_, m @ ..] = s { m[0] = 77; } }
fn swap2(s: &mut [i32; 4]) { let [a, b, ..] = s; let t = *a; *a = *b; *b = t; }
fn arr(a: [i32; 4]) -> i32 { match a { [1, ..] => 1, [.., 2] => 2, [_, x @ 5..=9, ..] => x, [_, _, r @ ..] => r[0] + r[1] } }
fn refrest(a: &[i32; 5]) -> i32 { let [_, m @ .., _] = a; m[0] + m[1] + m[2] + m.len() as i32 }
fn st(s: &str) -> i32 { match s { "" => 0, "a" => 1, "hello world" => 2, NAME => 3, "bobby" => 4, _ => -1 } }
fn st2(s: Option<&str>) -> i32 { match s { Some("x" | "yy") => 1, Some(_) => 2, None => 3 } }
fn bs(s: &[u8]) -> i32 { match s { b"GET" => 1, BYTES => 2, b"" => 3, _ => 4 } }
fn ba(s: &[u8; 3]) -> i32 { match s { b"abc" => 1, _ => 2 } }
fn rg(x: i32) -> i32 { match x { ..=-10 => 0, -9..0 => 1, 0 => 2, FIVE => 3, 1..100 => 4, 100.. => 5 } }
fn ru(x: u8) -> i32 { match x { ..LO => 0, LO..=20 => 1, 21..=200 => 2, 201.. => 3 } }
fn rc(x: char) -> i32 { match x { '\0'..'a' => 0, 'a'..='z' => 1, '{'.. => 2 } }
fn us(x: usize) -> i32 { match x { 0 => 0, 1..=9 => 1, 10.. => 2 } }
fn cst(p: (i32, char)) -> i32 { match p { PAIR => 1, (3, _) => 2, (.., 'x') => 3, (..) => 4 } }
fn csa(p: [u8; 3]) -> i32 { match p { ARR => 1, [1, ..] => 2, _ => 3 } }
fn csr(p: &&i32) -> i32 { match p { RR => 1, _ => 2 } }
fn assoc(x: u8) -> i32 { match x { <Q as HasK>::K => 1, u8::MAX => 2, i => i as i32 } }
fn t3(t: &T3) -> i32 { let T3(a, .., d) = t; let T3(.., c, _) = t; *a + *d as i32 + *c as i32 }
fn t3b(t: T3) -> i32 { match t { T3(1, ..) => 1, T3(.., 9) => 9, T3(_, true, ..) => 5, T3(..) => 0 } }
fn op(o: &Op) -> i32 { match o { Op::Add(a @ (1 | 2), b) => *a * 1000 + *b, Op::Add(a, b) => *a + *b, Op::Neg { v: n @ 0.. } => -*n, &Op::Neg { v } => v, Op::Nop => 99 } }
fn nested(x: Option<Option<&(i32, Option<u8>)>>) -> i32 { match x { Some(Some((n, Some(1 | 3..=5)))) => *n, Some(Some((_, None))) => -1, Some(None) | None => -2, Some(Some(&(n, Some(k)))) => n * k as i32 } }
fn mutm(p: &(i32, i32)) -> i32 { let &(mut a, b) = p; a += 1; a * b }
fn whole(v @ (a, _): (i32, i32)) -> i32 { v.0 + v.1 * a }
fn mk() -> [D; 5] { [D(0), D(1), D(2), D(3), D(4)] }
fn main() {
    { (sl(&[])).p(); (sl(&[4])).p(); (sl(&[4, 5])).p(); (sl(&[4, 5, 6, 7])).p(); w(10); }
    { (rest(&[1, 2, 3])).p(); (tail(&[5, 6, 0])).p(); (tail(&[1, 2, 3, 9])).p(); (tail(&[4])).p(); w(10); }
    { (len3(b"ax7")).p(); (len3(b"a77x")).p(); w(10); }
    let mut v = [1, 2, 3, 4]; muts(&mut v); { (v[0]).p(); (v[1]).p(); (v[2]).p(); (v[3]).p(); w(10); }
    swap2(&mut v); { (v[0]).p(); (v[1]).p(); w(10); }
    { (arr([1, 0, 0, 0])).p(); (arr([0, 0, 0, 2])).p(); (arr([0, 7, 0, 0])).p(); (arr([0, 0, 20, 30])).p(); w(10); }
    { (refrest(&[1, 2, 3, 4, 5])).p(); w(10); }
    { (st("")).p(); (st("a")).p(); (st("hello world")).p(); (st("bob")).p(); (st("bobby")).p(); (st("hello worle")).p(); w(10); }
    { (st2(Some("x"))).p(); (st2(Some("yy"))).p(); (st2(Some("yx"))).p(); (st2(None)).p(); w(10); }
    { (bs(b"GET")).p(); (bs(b"ab")).p(); (bs(b"")).p(); (bs(b"GEX")).p(); (ba(b"abc")).p(); (ba(b"abd")).p(); w(10); }
    { (rg(-10)).p(); (rg(-9)).p(); (rg(0)).p(); (rg(5)).p(); (rg(99)).p(); (rg(100)).p(); (rg(i32::MIN)).p(); w(10); }
    { (ru(9)).p(); (ru(20)).p(); (ru(200)).p(); (ru(255)).p(); w(10); }
    { (rc('A')).p(); (rc('q')).p(); (rc('\u{10ffff}')).p(); (us(0)).p(); (us(9)).p(); (us(usize::MAX)).p(); w(10); }
    { (cst((3, 'x'))).p(); (cst((3, 'y'))).p(); (cst((4, 'x'))).p(); (cst((4, 'y'))).p(); w(10); }
    { (csa([1, 2, 3])).p(); (csa([1, 2, 4])).p(); (csa([0; 3])).p(); (csr(&&7)).p(); (csr(&&8)).p(); w(10); }
    { (assoc(42)).p(); (assoc(255)).p(); (assoc(7)).p(); w(10); }
    { (t3(&T3(1, true, 'a', 4))).p(); (t3b(T3(1, true, 'a', 4))).p(); (t3b(T3(2, true, 'a', 9))).p(); (t3b(T3(2, true, 'a', 4))).p(); (t3b(T3(2, false, 'a', 4))).p(); w(10); }
    { (op(&Op::Add(2, 5))).p(); (op(&Op::Add(3, 5))).p(); (op(&Op::Neg { v: 4 })).p(); (op(&Op::Neg { v: -4 })).p(); (op(&Op::Nop)).p(); w(10); }
    { (nested(Some(Some(&(8, Some(4)))))).p(); (nested(Some(Some(&(8, None))))).p(); (nested(Some(None))).p(); (nested(Some(Some(&(8, Some(2)))))).p(); w(10); }
    { (mutm(&(4, 5))).p(); (whole((2, 3))).p(); w(10); }
    { let [a, ..] = mk(); { w(97); (a.0).p(); w(10); } } { w(45); w(10); }
    { let [_, b, .., e] = mk(); { w(98); (b.0).p(); w(101); (e.0).p(); w(10); } } { w(45); w(10); }
    { let [a, m @ .., _] = mk(); { w(109); (m[0].0).p(); (m.len()).p(); w(97); (a.0).p(); w(10); } } { w(45); w(10); }
    { let x = mk(); let [_, _, c, _, _] = x; { w(99); (c.0).p(); w(10); } } { w(45); w(10); }
    { let x = mk(); let [_, ref r, ..] = x; { w(114); (r.0).p(); w(10); } } { w(45); w(10); }
    { let x = mk(); match x { [D(0), a, rest @ ..] => { (a.0).p(); (rest.len()).p(); w(10); }, _ => {} } { w(124); w(10); } } { w(45); w(10); }
    { let x = [Some(D(7)), None, Some(D(8))]; if let [Some(a), None, ..] = x { { (a.0).p(); w(10); } } { w(124); w(10); } } { w(45); w(10); }
    { let x = (D(1), [D(2), D(3)], D(4)); let (.., [p, _], _) = x; { w(112); (p.0).p(); w(10); } } { w(45); w(10); }
    let f = |[a, b]: [i32; 2], (x, .., y): (i32, i32, i32)| a + b * x - y; { (f([1, 2], (3, 4, 5))).p(); w(10); }
    let z = [1, 2, 3]; let g = || { let [a, .., c] = z; a + c }; { (g()).p(); w(10); }
    let u = mk(); let h = move || { let [a, .., c] = u; { (a.0).p(); (c.0).p(); w(10); } }; h(); { w(45); w(10); }
    let mut k = [1, 2, 3]; let mut i = || { let [a, .., c] = &mut k; *a += 5; *c += 6; }; i(); { (k[0]).p(); (k[2]).p(); w(10); }
    let (mut i, [c, ..]) = (3, ['p', 'q']); i += 1; { (i).p(); (c).p(); w(10); }
    let r = match 7u8 { n @ (0..=3 | 7) if n > 5 => 1, 0..=100 | 150.. => 2, _ => 3 }; { (r).p(); w(10); }
    let e = Some(5); let Some(q) = e else { return }; { (q).p(); w(10); }
}
