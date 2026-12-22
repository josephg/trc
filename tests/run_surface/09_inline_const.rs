// `const { }` in bodies, also of generic fns.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(n: i32) { if n < 0 { unsafe { putchar(45); } w(-n); return; } if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); putchar(32); } }
fn d(n: i32) { if n > 9 { d(n / 10); } unsafe { putchar(48 + n % 10); } }
struct S<T>(T); trait K { const N: i32; } impl K for u8 { const N: i32 = 8; } impl K for u16 { const N: i32 = 16; }
struct D(i32); impl Drop for D { fn drop(&mut self) { w(self.0); } }
fn f<T: K>() -> i32 { (const { T::N * 2 }) + const { if T::N > 10 { 100 } else { 200 } } }
fn sz<T>() -> usize { const { core::mem::size_of::<T>() } }
fn g<T: K>() -> &'static [i32] { const { &[T::N, 1, 2] } }
fn none<T>() -> [Option<T>; 3] { [const { None }; 3] }
fn st() -> &'static str { const { "hey" } }
macro_rules! m { ($e:expr) => { const { $e + 1 } } }
fn pick(c: bool) -> i32 { const { assert!(1 < 2) }; if c { const { 5 } } else { const { let x = [1, 2, 3]; x[2] } } }
fn main() {
    w(f::<u8>()); w(f::<u16>()); w(sz::<u64>() as i32); w(g::<u8>()[0]); w(g::<u16>()[0]); w(g::<u16>().len() as i32);
    let a = none::<D>(); w(if let [None, _, None] = a { 1 } else { 0 }); w(st().len() as i32); w(m!(4)); w(pick(true) + pick(false));
    let v: u8 = const { 200 + 50 }; w(v as i32); let x = const { 3 }; let y: i64 = x; w(y as i32); let t = const { (1u8, 2, 'c') }; w(t.1 + t.0 as i32);
    let d = const { D(77) }; let c = || const { 6 } + 1; w(c()); const { () } let z = const { &&9 }; w(**z);
    let q: Option<u8> = const { None }; w(q.is_none() as i32); let p: fn(i32) = const { w }; p(12);
    w(ops(64)); while const { false } {} let arr = [const { 7u16 }; 4]; w(arr[3] as i32);
}
fn ops(x: i32) -> i32 { x / const { 4 } / 2 + 3 * const { 5 } - const { 1 } }
