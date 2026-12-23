// flags: -O -C debug-assertions=on
// Locals that must stay whole: read at another type, in parts that overlap, through an address; and those that may be split.
extern "C" { fn putchar(c: i32) -> i32; }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23) }
fn show(h: u64) { let mut i = 60; loop { let d = (h >> i & 15) as i32; unsafe { putchar(if d > 9 { 87 + d } else { 48 + d }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }
static mut H: u64 = 0;
fn p(x: u64) { unsafe { H = mix(H, x); } }
fn end() { unsafe { show(H); H = 0; } }
#[inline(never)] fn b<T>(x: T) -> T { x }
#[repr(C)] union U { i: u32, f: f32, b: [u8; 4], h: (u16, u16) }
#[repr(C, packed)] #[derive(Clone, Copy)] struct K { a: u8, b: u32, c: u16, d: u64 }
#[repr(C)] #[derive(Clone, Copy)] struct Q { a: u32, b: u32, c: u64 }
#[derive(Clone, Copy, PartialEq)] enum E { A, B(u8, u32), C { x: u64 }, D([u16; 3]) }
#[repr(u32)] #[derive(Clone, Copy)] enum R { X(u32) = 7, Y(f32) = 9 }
#[repr(align(16))] #[derive(Clone, Copy)] struct Al { a: u8, b: u32 }
fn bits(f: f32) -> u32 { let u = U { f }; unsafe { u.i } }
fn high(x: u64) -> u32 { let a = unsafe { core::mem::transmute::<u64, [u32; 2]>(x) }; a[1] ^ a[0].rotate_left(5) }
fn e(k: u32) -> E { match k & 3 { 0 => E::A, 1 => E::B(k as u8, k * 3), 2 => E::C { x: k as u64 * 0x1_0000_0001 }, _ => E::D([k as u16, 2, 3]) } }
fn val(e: E) -> u64 { match e { E::A => 1, E::B(a, c) => a as u64 + c as u64, E::C { x } => x, E::D([a, c, d]) => a as u64 * 100 + c as u64 * 10 + d as u64 } }
fn pack(x: u32) -> K { K { a: x as u8, b: x * 5, c: x as u16 + 1, d: (x as u64) << 33 } }
fn tail(q: Q) -> (u32, u64) { (q.b, q.c) }
fn opt(x: u32) -> Option<(u32, u32)> { if x & 1 == 0 { Some((x, x + 1)) } else { None } }
fn next(x: Option<(u32, u32)>) -> Option<u32> { let (a, c) = x?; a.checked_sub(3)?.checked_add(c) }
fn main() {
    p(bits(b(1.5)) as u64); let mut u = U { i: b(0x4048_F5C3) }; p(unsafe { u.b[1] } as u64); u.h.1 = 0x4000; p(unsafe { u.f }.to_bits() as u64); unsafe { u.b[0] = 1; p(u.i as u64); } end();
    p(high(b(0x1234_5678_9ABC_DEF0)) as u64); let mut k = pack(b(77)); k.b += 1; let c = k; k.d = 4; p(k.a as u64); p({ k.b } as u64); p({ c.c } as u64); p({ c.d }); p({ k.d }); end();
    let mut q = Q { a: b(1), b: 2, c: 3 }; let w = &mut q as *mut Q as *mut u64; unsafe { *w = 0x0000_0009_0000_0008; } p(q.a as u64); p(tail(q).0 as u64); q.c = 5; p(unsafe { *w.add(1) }); p(unsafe { *(&q as *const Q as *const u16).add(2) } as u64); end();
    let mut i = 0; let mut last = E::A; while i < 40 { let x = e(b(i)); p(val(x)); if x == last { p(1); } if let E::B(a, _) = x { last = E::B(a, i); } else { last = e(i + 1); } p(val(last)); i += 1; } end();
    let mut r = R::X(b(0x3F80_0000)); if let R::X(ref mut x) = r { *x += 1; } p(match r { R::X(x) => x as u64, R::Y(f) => f as u64 }); r = R::Y(2.5); p(match r { R::X(x) => x as u64, R::Y(f) => (f * 2.0) as u64 }); p(unsafe { *(&r as *const R as *const u32) } as u64); end();
    let mut a = Al { a: b(3), b: 4 }; let z = a; a.b = 6; p(&a as *const Al as u64 & 15); p(z.b as u64 + a.b as u64 * 10 + a.a as u64 * 100); end();
    i = 0; while i < 12 { p(match next(opt(b(i))) { Some(x) => x as u64, None => 1000 }); i += 1; } end();
    let mut t = ((b(1u8), 2u32), [3u16, 4]); let s = t; t.0 .1 += 5; t.1[1] = 9; let i = b(1usize); p(t.1[i] as u64 + s.1[i] as u64 * 100); p((s.0 .1 + t.0 .1) as u64); let m = &mut t.0; m.0 = 8; p(t.0 .0 as u64); end();
    let mut arr = [[0u32; 3]; 3]; let mut i = 0; while i < 9 { arr[i / 3][i % 3] = i as u32 * b(3); i += 1; } let c = arr; arr[1] = arr[2]; arr[2][0] = 1; i = 0; while i < 9 { p((arr[i / 3][i % 3] * 100 + c[i % 3][i / 3]) as u64); i += 1; } end();
    let x: u128 = (b(1u128) << 100) | 77; let y = unsafe { core::mem::transmute::<u128, [u64; 2]>(x) }; p(y[0]); p(y[1]); let v: i128 = -b(5i128); p((v >> 64) as u64); p(v as u64); end();
    let un: core::mem::MaybeUninit<Q> = core::mem::MaybeUninit::uninit(); let mut un = un; unsafe { (*un.as_mut_ptr()).b = 5; (*un.as_mut_ptr()).a = 6; p((*un.as_ptr()).a as u64 * 10 + (*un.as_ptr()).b as u64); } end();
}
