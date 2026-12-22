macro_rules! mk { ($n:ident, $p:pat, $t:ty) => { trait $n { fn f($p: $t) {} } }; }
macro_rules! nm { ($i:ident) => { trait Z { fn g($i: u8); } } } nm!(q);
macro_rules! st { ($($i:ident),*) => { struct G<$($i),*>($($i),*); #[derive(Clone, Copy)] struct H<$($i),*>($($i),*); } } st!(A, B, C);
macro_rules! lb { ($l:lifetime) => { $l: loop { break $l } } }
mk!(Y, (_a, _b), (u8, u8)); const C: u8 = 1; static S: u8 = 2; struct U; enum E { V, W(u8) } use E::*;
fn main() { let c = 1; match c { C => {} _ => panic!() } let U = U; match V { V => {} W(ref w) => { let _ = w; } } lb!('a); let v = [&1u8, &2]; let [&a, ref b] = v; assert!(a + **b == 3); let mut s = (1, &mut 5); let (ref mut p, &mut ref mut r) = s; *p += 1; *r += 1; assert!(s.0 == 2 && *s.1 == 6 && S == 2); }
