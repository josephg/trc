// What the lints and checks of constants with cells and of orderings let pass.
use std::cell::Cell; use std::sync::atomic::{fence, AtomicU8, AtomicUsize, Ordering::{self, *}};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i32) { unsafe { putchar(48 + x / 10 % 10); putchar(48 + x % 10); putchar(10); } }
static G: AtomicU8 = AtomicU8::new(3);
struct R { a: &'static AtomicU8, b: &'static Option<Cell<u8>>, c: &'static [Option<Cell<u8>>] } unsafe impl Sync for R {}
static S: R = R { a: &G, b: &None, c: &[None, None] }; const C: &Option<Cell<u8>> = &None; const E: &[Cell<u8>] = &[]; const N: Option<Cell<u8>> = None; const M: &Option<Cell<u8>> = &N;
const RAW: *const Cell<i32> = &5i32 as *const i32 as *const Cell<i32>; // of a raw pointer nobody knows what was borrowed
const LEN: usize = { let c = Cell::new(4); let r = &c; r as *const Cell<i32>; 4 }; // a borrow that does not outlive the constant
struct H { v: u8 } impl H { fn load(&self, o: Ordering) -> u8 { if let Release = o { self.v } else { 0 } } fn store(&self, _: u8, o: Ordering) { if let Acquire = o { p(41) } } }
mod mine { #[derive(PartialEq)] pub enum Ordering { Release } pub fn fence(_: super::Ordering) { super::p(42) } }
const O: Ordering = Acquire;
macro_rules! get { ($s:expr, $f:tt $($r:tt)*) => { $s.$f $($r)* }; } macro_rules! id { ($s:expr, $f:ident) => { get!($s, $f) }; }
fn main() {
    S.a.fetch_add(1, AcqRel); p(G.load(Acquire) as i32); p(S.b.is_none() as i32 + S.c.len() as i32 + C.is_none() as i32 + E.len() as i32 + M.is_none() as i32); p(unsafe { *(RAW as *const i32) }); p(LEN as i32);
    let h = H { v: 7 }; p(h.load(Ordering::Release) as i32); h.store(1, Acquire); mine::fence(Relaxed); fence(Release); fence(SeqCst);
    let x = AtomicUsize::new(1); p(x.compare_exchange(1, { fence(AcqRel); 2 }, AcqRel, O).is_ok() as i32); p(x.fetch_update(Release, Relaxed, |x| { let _ = Release; Some(x + 1) }).unwrap() as i32); p(x.load(if h.v == 7 { SeqCst } else { Release }) as i32);
    p(get!((1, (2, 3)), 1.1)); p(get!(h, v) as i32); p(id!(h, v) as i32); p(get!((8, 9), 0));
}
