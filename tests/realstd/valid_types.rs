// Programs that were rejected: `impl Trait` within the `dyn` of a provided method's result, parameters behind `...`,
// types of fns that return what has no size, fragments of macros as names of attributes and fields.
use std::ffi::{c_char, c_int};
use std::fmt::Debug;

trait Test {
    fn numbers(&self) -> Box<dyn Iterator<Item = impl Into<u64> + Debug>> { Box::new([1u32, 2].into_iter()) }
    fn boxed(&self) -> Box<impl Iterator<Item = u32>> { Box::new([3u32].into_iter()) }
}
struct S;
impl Test for S {}

extern "C" { fn snprintf(to: *mut c_char, size: usize, format: *const c_char, ...) -> c_int; }
fn show<T: Copy, U: Copy>(t: T, u: U) -> String {
    let mut to = [0u8; 64];
    let n = unsafe { snprintf(to.as_mut_ptr().cast(), 64, c"%lld %g %lld".as_ptr(), t, u, 5i64) };
    String::from_utf8(to[..n as usize].to_vec()).unwrap()
}

type Never = fn(str) -> [u8];
struct Holds { f: Option<fn(i32) -> dyn Debug>, g: Option<Box<dyn Fn() -> str>> }
#[allow(dead_code)]
fn unused(f: impl Fn() -> dyn Debug) { let _ = &f; }

macro_rules! attributes {
    ($m:meta, $p:path, $i:ident, $e:expr) => { #[$m] #[doc = $e] fn a() -> i32 { 1 } #[$i] fn b() -> i32 { 2 } #[cfg_attr(all(), $m)] fn c() -> i32 { 3 } #[$p] fn d() -> i32 { 4 } };
}
attributes!(inline, inline, inline, "text");
macro_rules! field { ($s:expr, $i:tt) => { $s.$i } }

fn main() {
    println!("{:?} {}", S.numbers().collect::<Vec<_>>(), S.numbers().map(|x| x.into()).sum::<u64>());
    println!("{:?}", S.boxed().next());
    println!("{} | {}", show(60i64, 2.5f64), show(-1i64, 1e10f64));
    let (x, never) = (Holds { f: None, g: None }, None::<Never>);
    println!("{} {} {}", x.f.is_none(), x.g.is_none(), never.is_none());
    println!("{} {}", a() + b() + c() + d(), field!((1, 2), 1));
}
