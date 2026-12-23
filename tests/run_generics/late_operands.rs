// Operators whose left operand turns out to be no number only later, `x as _` to what something behind it tells, and assignments with operators.
use std::{error::Error, ops::*};
#[derive(Debug, Clone, Copy, PartialEq)] struct F(f32);
#[derive(Debug, Clone, Copy, PartialEq)] struct Row([u32; 5]);
#[derive(Debug, Clone, PartialEq)] struct Big(u64);
fn made<T: Default>() -> T { T::default() }
impl Default for F { fn default() -> F { F(3.0) } }
impl Default for Row { fn default() -> Row { Row([1, 2, 3, 4, 5]) } }
impl Add for F { type Output = F; fn add(self, o: F) -> F { F(self.0 + o.0) } }
impl Mul<f32> for F { type Output = F; fn mul(self, o: f32) -> F { F(self.0 * o) } }
impl Sub<f32> for F { type Output = f32; fn sub(self, o: f32) -> f32 { self.0 - o } }
impl AddAssign<f32> for F { fn add_assign(&mut self, o: f32) { self.0 += o * 2.0; } }
impl MulAssign for F { fn mul_assign(&mut self, o: F) { self.0 *= o.0; } }
impl Add for Row { type Output = Row; fn add(self, o: Row) -> Row { let mut r = self; for i in 0..5 { r.0[i] += o.0[i]; } r } }
macro_rules! big { ($($t:ident $f:ident $r:ty),*) => { $( impl $t<$r> for Big { type Output = Big; fn $f(self, o: $r) -> Big { Big($t::$f(self.0, u64::from(o))) } } impl<'a> $t<$r> for &'a Big { type Output = Big; fn $f(self, o: $r) -> Big { Big($t::$f(self.0, u64::from(o))) } } )* } }
impl From<Big> for u64 { fn from(b: Big) -> u64 { b.0 } }
big! { Shl shl u8, Shl shl u32, Div div u32, Div div u64, Div div Big, Add add Big, Add add u32 }
impl Shl<i32> for &Big { type Output = Big; fn shl(self, o: i32) -> Big { Big(self.0 << o) } }
fn step(b: &Big, f: impl Fn(&Big) -> Big) -> Big { f(b) }
struct Chain { out: Option<Box<dyn Fn(u32) -> u32>>, why: Option<Box<dyn Error + Send + Sync>> }
impl Chain {
    fn set<G: Fn(u32) -> u32 + 'static>(&mut self, g: Option<G>) { self.out = g.map(|g| Box::new(g) as _); }
    fn why(&self) -> Option<&(dyn Error + 'static)> { self.why.as_ref().map(|e| e.as_ref() as _) }
}
fn main() {
    let a = made(); let b = a + F(1.0); let _: F = a; println!("{b:?}");
    let a = made(); let b = a + Row([1; 5]); let _: Row = a; println!("{b:?}");
    let mut v = Default::default(); let w = v * 2.0; let z = v - 1.0; println!("{w:?} {z:?}"); v = F(1.0); println!("{v:?}");
    let s = [1u8, 2].iter().map(|x| F(*x as f32)).fold(made(), |a, b| a + b); let _: F = s; println!("{s:?}");
    let mut c = made(); c += 1.5; c *= F(2.0); let _: F = c; println!("{c:?}");
    let mut n = made(); n += 1u8; n <<= 3; let _: u8 = n; println!("{n}");
    println!("{:?}", step(&Big(10), |b| { let q = b / 3u32; let t = (b << 1) + q; t / 3u32 }));
    let mut c = Chain { out: None, why: Some("no".into()) }; let k = 5; c.set(Some(move |x| x + k)); println!("{} {}", c.out.unwrap()(1), Chain { out: None, why: c.why.take() }.why().unwrap());
    println!("{}", Some(3u8).map(|x| x as _).unwrap_or(4u64));
}
