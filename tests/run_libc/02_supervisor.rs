// cfg in odd places: nested predicates, cfg_attr making derives, items that would not type-check, code that shadows, cfg inside macros.
extern "C" { fn putchar(c: i32) -> i32; }
fn put(mut n: u32) { let mut d = [0u8; 10]; let mut i = 0; loop { d[i] = (n % 10) as u8; n /= 10; i += 1; if n == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(48 + d[i] as i32); } } unsafe { putchar(10); } }
#[cfg(not(any(unix, not(unix))))] fn pick() -> u32 { missing::path(1, 2) }
#[cfg(all(any(windows, unix), not(all())))] fn pick() -> u32 { 1 }
#[cfg(all(any(windows, unix), all(), not(any())))] fn pick() -> u32 { 2 }
#[cfg(any())] use nothing::{a, b::{c, d}};
#[cfg(any())] const T: [u32; { 1 + 1 }] = [1, 2];
#[cfg(any())] impl<T> Gone<T> where T: Copy { fn a() {} }
#[cfg_attr(all(), derive(Clone, Copy))] #[cfg_attr(any(), derive(Clone))] struct P { #[cfg(any())] x: Missing<u8, (u8, u8)>, #[cfg(all())] y: u32, z: u32 }
enum E { #[cfg(any())] A { q: Nope }, B, #[cfg(all())] C(u32), #[cfg(any())] D }
macro_rules! m { ($($(#[$a:meta])* fn $n:ident = $v:expr;)*) => { $($(#[$a])* fn $n() -> u32 { $v })* } }
m! { #[cfg(any())] fn w = 10; #[cfg(all())] fn w = 20; #[cfg_attr(any(), cfg(any()))] fn v = 30; #[cfg_attr(all(), cfg(any()))] fn v = 40; }
mod inner { #[cfg(any())] pub fn f() -> u32 { 5 } #[cfg(not(any()))] pub fn f() -> u32 { 6 } #[cfg(any())] pub mod gone { fn f( ) { } } }
struct W<T>(#[cfg(all())] T, #[cfg(any())] u64);
fn main() {
    let x = 1;
    #[cfg(any())] let x = 2;
    #[cfg(not(any()))] let x = x + 10;
    #[cfg(any())] { nope(); }
    #[cfg(all())] { put(x); }
    #[cfg(any())] if x > 1 { nope() } else { nope2() }
    let p = P { y: 3, z: 4 }; let q = p; put(p.y + q.z);
    let e = if cfg!(unix) { E::C(7) } else { E::B };
    put(match e { #[cfg(any())] E::A { q } => 1, E::B => 2, #[cfg(all())] E::C(n) if n > 100 => 3, #[cfg(any())] E::D => 4, E::C(n) => n });
    put(pick()); put(w()); put(v()); put(inner::f()); put(W(8u32).0);
    put(cfg!(any(all(unix, not(windows)), windows)) as u32 + cfg!(target_pointer_width = "64") as u32 * 2 + cfg!(feature = "x") as u32 * 4);
    put(core::mem::size_of::<P>() as u32 + core::mem::size_of::<W<u8>>() as u32);
}
