// Much syntax, all of it right: only the wrong type is told.
use std::fmt::{self, Debug};
trait Shape<'a, T: 'a + ?Sized = str>: Debug where T: Debug { type Out<'b>: Iterator<Item = &'b u8> where Self: 'b; const N: usize = 3; fn area(&self) -> f64 { 0.0 } }
#[derive(Debug, Clone)]
enum Kind<const N: usize> { Unit, Tuple([u8; N], fn(u8, x: u16) -> i32), Named { r#type: *const u8 } }
macro_rules! make { ($($n:ident: $t:ty),* $(,)?) => { $(#[allow(dead_code)] pub(crate) static $n: $t = 0;)* } }
make!(A: u8, B: u16,);
impl<const N: usize> fmt::Display for Kind<N> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{N}") } }
unsafe extern "C" { safe fn abs(x: i32) -> i32; static environ: *const u8; }
fn walk(l: &[i32]) -> impl Iterator<Item = i32> + '_ { l.iter().map(|&x| -> i32 { x << 1 >> 1 }) }
fn pick(x: Option<(i32, &str)>) -> i32 {
    let Some((n @ 1..=9 | n @ -3..0, ref s)) = x else { return if let None = x { 0 } else { 1 } };
    let t = ((1, 2), 3);
    'a: loop { break 'a t.0.1 + s.len() as i32 + n + <i32 as From<u8>>::from(b'a') + unsafe { *&raw const n } }
}
fn main() {
    let _ = (walk(&[1, 2]).sum::<i32>(), pick(None), Kind::<{ 1 + 1 }>::Unit);
    let _: u32 = "text"; //~ ERROR
}
