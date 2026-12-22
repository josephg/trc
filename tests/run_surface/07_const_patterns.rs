// Constants of structs and enums as patterns.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n > 9 { dig(n / 10); } w(48 + (n % 10) as u8); }
trait Pr { fn p(&self); }
impl Pr for i32 { fn p(&self) { if *self < 0 { w(b'-'); dig(-(*self as i64) as u64); } else { dig(*self as u64); } w(b' '); } }
impl Pr for u8 { fn p(&self) { dig(*self as u64); w(b' '); } }
impl Pr for usize { fn p(&self) { dig(*self as u64); w(b' '); } }
impl Pr for bool { fn p(&self) { (*self as i32).p(); } }
impl Pr for char { fn p(&self) { (*self as i32).p(); } }
#[derive(PartialEq, Eq, Clone, Copy)] enum E { A, B(u8, bool), C { s: &'static str } }
#[derive(PartialEq, Eq)] struct P { e: E, t: (i32, Option<char>), r: &'static [u16] }
#[derive(PartialEq)] struct G<T>(T, Option<T>);
const A: E = E::A;
const B: E = E::B(3, true);
const C: E = E::C { s: "text" };
const Q: P = P { e: B, t: (-1, Some('z')), r: &[1, 2, 3] };
const N: Option<E> = None;
const S: Option<&P> = Some(&Q);
const H: G<i8> = G(-5, None);
impl E { const LAST: E = C; const ALL: [E; 3] = [A, B, C]; }
fn e(x: E) -> i32 { match x { A => 1, B => 2, E::LAST => 3, E::B(..) => 4, E::C { .. } => 5 } }
fn p(x: &P) -> i32 { match *x { Q => 1, P { e: B, .. } => 2, P { t: (.., None), .. } => 3, _ => 4 } }
fn o(x: Option<E>) -> i32 { match x { N => 0, Some(A) => 1, Some(E::B(..)) => 2, Some(C) => 3, Some(_) => 4 } }
fn main() {
    { (e(E::A)).p(); (e(E::B(3, true))).p(); (e(E::B(3, false))).p(); (e(E::C { s: "text" })).p(); (e(E::C { s: "texu" })).p(); w(10); }
    { (p(&P { e: B, t: (-1, Some('z')), r: &[1, 2, 3] })).p(); (p(&P { e: B, t: (-1, Some('z')), r: &[1, 2] })).p(); (p(&P { e: A, t: (0, None), r: &[] })).p(); (p(&P { e: A, t: (0, Some('a')), r: &[] })).p(); w(10); }
    { (o(None)).p(); (o(Some(A))).p(); (o(Some(C))).p(); (o(Some(E::C { s: "" }))).p(); w(10); }
    let q = P { e: B, t: (-1, Some('z')), r: &[1, 2, 3] };
    { (match Some(&q) { S => 1, _ => 2 }).p(); w(10); }
    { (match G(-5i8, None) { H => 1, _ => 2 }).p(); (match G(-5i8, Some(1)) { H => 1, _ => 2 }).p(); w(10); }
    { (match [A, B, C] { E::ALL => 1, _ => 2 }).p(); (match [A, C, C] { E::ALL => 1, _ => 2 }).p(); w(10); }
}
