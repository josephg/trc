extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn out(n: u64) { num(n); unsafe { putchar(32); } }
#[repr(C, packed)] #[derive(Clone, Copy)] struct P { a: u8, b: u32, c: u16, d: u64 }
#[repr(C, packed(2))] struct P2 { a: u8, b: u32, c: u8 }
#[repr(C, align(16))] #[derive(Clone, Copy)] struct A16 { a: u8 }
#[repr(C)] struct H { x: u8, y: A16, z: P }
#[repr(u8)] #[derive(Clone, Copy)] enum E8 { A = 250, B, C = b'z' }
#[repr(i64)] #[derive(Clone, Copy)] enum E64 { Min = i64::MIN, M = -1 }
#[repr(C)] #[derive(Clone, Copy)] enum EC { X, Y = 70000 }
#[repr(u16)] enum F { A(u8), B { x: u32, y: u8 }, C }
#[repr(C)] enum G { A(u8, u64), B(u16), C }
#[repr(C, u8)] enum GC { A(u32), B(u8) }
#[repr(transparent)] struct T(u32);
fn f(x: &F) -> u64 { match x { F::A(v) => *v as u64, F::B { x, y } => *x as u64 + *y as u64, F::C => 9 } }
fn main() {
    out(core::mem::size_of::<P>() as u64); out(core::mem::size_of::<P2>() as u64); out(core::mem::size_of::<A16>() as u64); out(core::mem::size_of::<H>() as u64); out(core::mem::size_of::<E8>() as u64); out(core::mem::size_of::<E64>() as u64); out(core::mem::size_of::<EC>() as u64);
    out(core::mem::size_of::<F>() as u64); out(core::mem::size_of::<G>() as u64); out(core::mem::size_of::<GC>() as u64); out(core::mem::size_of::<T>() as u64);
    let mut p = P { a: 1, b: 0xdead_beef, c: 7, d: 1 << 63 }; p.b += 1; let q = [p, p]; out({ q[1].b } as u64); out(q[1].d >> 60);
    let raw = &raw const q[1].d; out(unsafe { *(raw as *const u8).add(7) } as u64); let bytes = &q as *const P as *const u8; out(unsafe { *bytes.add(15 + 1) } as u64);
    let h = [H { x: 1, y: A16 { a: 2 }, z: p }, H { x: 3, y: A16 { a: 4 }, z: p }]; out((&h[1].y as *const A16 as usize % 16) as u64); out(h[1].y.a as u64 + h[0].x as u64);
    out(E8::B as u64); out(E8::A as i8 as u8 as u64); out(E8::C as u64); out((E64::Min as i64 as u64) >> 63); out((E64::M as i64 + 2) as u64); out(EC::Y as u64 + EC::X as u64);
    out(f(&F::A(4)) + f(&F::B { x: 100, y: 5 }) + f(&F::C)); let g = G::A(3, 1 << 40); out(match g { G::A(a, b) => b + a as u64, G::B(x) => x as u64, G::C => 0 });
    let c = GC::B(8); out(unsafe { *(&c as *const GC as *const u8) } as u64); out(T(5).0 as u64); let _ = (GC::A(1), G::B(1), G::C, P2 { a: 1, b: 2, c: 3 }.c);
}
