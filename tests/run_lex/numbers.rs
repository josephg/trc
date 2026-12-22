extern "C" { fn putchar(c: i32) -> i32; }
fn b(s: &[u8]) { let mut i = 0; while i < s.len() { let h = |d: u8| unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); }; h(s[i] >> 4); h(s[i] & 15); i += 1; } unsafe { putchar(10); } }
fn p(s: &str) { b(s.as_bytes()); }
fn n(x: u32) { let l = [(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8, x as u8]; b(&l); }

fn f(x: f64) { let u = unsafe { *(&x as *const f64 as *const u64) }; n((u >> 32) as u32); n(u as u32); }
fn g(x: f32) { n(unsafe { *(&x as *const f32 as *const u32) }); }
struct W { v: (u32, (u32, (u32, f64))) }
impl W { fn max(&self) -> u32 { 1 } }
macro_rules! tup { ($e:expr) => { $e.1.0 } } macro_rules! count { () => { 0u32 }; ($t:tt $($r:tt)*) => { 1u32 + count!($($r)*) } }
fn main() {
    f(1.); f(1.0); f(1e3); f(1E3); f(1e+3); f(1e-3); f(1_000.5_5); f(1.5e1_0); f(1f64); g(1f32); g(1.5_f32); f(0.1); g(0.1); f(1e_1); f(01.5); f(1_f64); f(1e308); f(4.9e-324); f(2.4703282292062327e-324); f(2.4703282292062328e-324); g(16777217.0); g(1.17549435e-38); f(1.7976931348623157e308);
    f(9007199254740993.0); f(0.1e1f64); g(3.4028235677973366e38); g(7.0064923216240853546186479164495e-46); g(7.0064923216240853546186479164496e-46);
    n(0x_ff); n(0b1_01); n(0o17u32); n(1_0u8 as u32); n(0xfu8 as u32); n(00012); n(4_294_967_295); n(0xe+1); n(0x1f32); let mut k = 0; for i in 1..3 { k += i; } n(k); for i in 1..=3u32 { k += i } n(k);
    let w = W { v: (1, (2, (3, 4.5))) }; n(w.v.0); n(w.v.1.0); n(w.v.1.1.0); f(w.v.1.1.1); n(w.max()); let t = ((1u32, 2u32), 3u32); n(t.0.1); n(t.0 .1); n(t.0. 1);
    let mut z = ((1u32, 2u32), 3u32); z.0.1 = 7; z.0.0 += 1; n(z.0.1 + z.0.0); let c = || z.0.1; n(c()); n(tup!((1, (5u32, 6)))); n(count!(1.0 t.0.1 1..2 1.max 1.e3 1.0.0)); n(1.5 as u32); n((2.0_f64 * 3.) as u32);
}
