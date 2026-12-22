// `repr`: sizes, alignment, discriminants, unaligned fields. The same as rustc prints.
#![crate_name = "named"]
extern "C" { fn putchar(c: i32) -> i32; }
fn put(n: u64) { if n > 9 { put(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn say(n: u64) { put(n); unsafe { putchar(32); } }
fn sayi(n: i64) { if n < 0 { unsafe { putchar(45); } } say(if n < 0 { (n as u64).wrapping_neg() } else { n as u64 }); }
fn nl() { unsafe { putchar(10); } }

#[repr(C, packed)] #[derive(Clone, Copy)] struct P { a: u8, b: u64, c: [u16; 3], d: (u8, u32), p: *const u8 }
#[repr(C, packed(2))] #[derive(Clone, Copy)] struct P2 { a: u8, b: u32, c: u8, d: u64 }
#[repr(C, packed)] #[derive(Clone, Copy)] struct G<T, U>(u8, T, U);
#[repr(align(16))] #[derive(Clone, Copy)] struct A16(u8);
#[repr(C, align(8))] #[derive(Clone, Copy)] struct A8 { a: u8, b: u16 }
#[repr(align(2), align(4))] struct Two(u8, u8);
#[repr(transparent)] #[derive(Clone, Copy)] struct T(u64);
#[repr(transparent)] #[derive(Clone, Copy)] struct Tg<X>((), X, [u8; 0]);
#[repr(Rust)] struct R(u8);
#[repr()] struct No(u8);
#[repr(u8)] #[derive(Clone, Copy)] enum E8 { A = b'x', B, C = 255 }
#[repr(i8)] #[derive(Clone, Copy)] enum I8 { A = -128, B, C = 127 }
#[repr(u16)] #[derive(Clone, Copy)] enum E16 { A, B }
#[repr(u64)] #[derive(Clone, Copy)] enum E64 { A = 0xffff_ffff_ffff_fff0, B, C = !0 }
#[repr(i64)] #[derive(Clone, Copy)] enum I64 { A = i64::MIN, B, C = i64::MAX }
#[repr(usize)] #[derive(Clone, Copy)] enum Us { A = 7usize, B }
#[repr(C)] #[derive(Clone, Copy)] enum Ec { A, B = 200, C }
#[repr(C)] #[derive(Clone, Copy)] enum En { A = -1, B }
#[repr(align(8))] #[derive(Clone, Copy)] enum Ea { A = 3, B }
#[repr(u8)] #[derive(Clone, Copy)] enum Pay { A(u32), B { x: u8, y: u64 }, C = 9 }
#[repr(C)] #[derive(Clone, Copy)] enum PayC { A(u8), B(u16, u8), C }
#[repr(C)] #[derive(Clone, Copy)] enum PayC8 { A(u8), B(u8, u64), C }
#[repr(C, u8)] #[derive(Clone, Copy)] enum PayCu { A(u8), B(u8, u32), C }
#[repr(C, u8)] #[derive(Clone, Copy)] enum PayG<T> { A(u8), B(u8, T), C }
macro_rules! made { ($(#[$m:meta])* $n:ident $r:ident) => { $(#[$m])* #[repr($r)] #[derive(Clone, Copy)] enum $n { A, B } } }
made! { #[cfg_attr(all(), repr(align(4)))] Made u8 }

#[repr(C, packed)] struct Pa(u8, A16, (A8, u8), u8);
struct Loud(u8);
impl Drop for Loud { fn drop(&mut self) { say(self.0 as u64); } }
#[repr(packed)] struct Pd { a: u8, l: Loud, b: u32 }

const SP: P = P { a: 1, b: 0x0102030405060708, c: [1, 2, 3], d: (4, 5), p: 0 as *const u8 };
const CP: P2 = P2 { a: 9, b: 70000, c: 3, d: 1 << 40 };
static AL: [A16; 3] = [A16(1), A16(2), A16(3)];

fn gen<T: Copy, U: Copy>(g: G<T, U>) -> (U, T) { let G(_, t, u) = g; (g.2, if true { t } else { let _ = u; g.1 }) }
fn addr<X>(x: &X) -> u64 { x as *const X as usize as u64 }
fn pay(p: Pay) -> u64 { match p { Pay::A(x) => x as u64, Pay::B { x, y } => x as u64 + y, Pay::C => 5 } }
fn payc(p: &PayC8) -> u64 { match *p { PayC8::A(x) => x as u64, PayC8::B(x, y) => x as u64 * 100 + y, PayC8::C => 5 } }
fn payg<T: Copy>(p: PayG<T>, d: T) -> T { match p { PayG::B(_, t) => t, _ => d } }

fn main() {
    say(core::mem::size_of::<P>() as u64 - core::mem::size_of::<usize>() as u64); say(core::mem::size_of::<P2>() as u64); say(core::mem::size_of::<G<u32, u64>>() as u64); say(core::mem::size_of::<G<A2, [u16; 5]>>() as u64); nl();
    say(core::mem::size_of::<Pa>() as u64); say(core::mem::size_of::<A16>() as u64); say(core::mem::size_of::<A8>() as u64); say(core::mem::size_of::<Two>() as u64); say(core::mem::size_of::<T>() as u64); say(core::mem::size_of::<Tg<u16>>() as u64); say(core::mem::size_of::<R>() as u64 + core::mem::size_of::<No>() as u64); nl();
    say(core::mem::size_of::<E8>() as u64); say(core::mem::size_of::<I8>() as u64); say(core::mem::size_of::<E16>() as u64); say(core::mem::size_of::<E64>() as u64); say(core::mem::size_of::<I64>() as u64); say((core::mem::size_of::<Us>() == core::mem::size_of::<usize>()) as u64);
    say(core::mem::size_of::<Ec>() as u64); say(core::mem::size_of::<En>() as u64); say(core::mem::size_of::<Ea>() as u64); say(core::mem::size_of::<Made>() as u64); nl();
    say(core::mem::size_of::<Pay>() as u64); say(core::mem::size_of::<PayC>() as u64); say(core::mem::size_of::<PayC8>() as u64); say(core::mem::size_of::<PayCu>() as u64); say(core::mem::size_of::<PayG<u16>>() as u64); say(core::mem::size_of::<PayG<u64>>() as u64); nl();
    say(E8::A as u64); say(E8::B as u64); sayi(E8::C as i8 as i64); say(E8::C as u32 as u64); sayi(I8::A as i64); sayi(I8::B as i64); say(I8::C as u64); say(E16::B as u64); nl();
    say(E64::A as u64); say(E64::B as u64 & 15); sayi(E64::C as i64); sayi(I64::B as i64 + 1); say(I64::C as u64); say(Us::B as u64); say(Ec::C as u64); sayi(En::A as i64); say(En::B as u64); say(Ea::A as u64); let ea = Ea::B; say(ea as u64); say(Made::B as u64); nl();
    for e in 0..3 { let e = if e == 0 { E64::A } else if e == 1 { E64::B } else { E64::C }; say(match e { E64::A => 1, E64::B => 2, E64::C => 3 }); } nl();
    let mut p = SP;
    p.b += 1; p.c[1] = 77; p.d.1 = 0xffff_ffff; let i = 2; p.c[i] += 1;
    say(p.b); say(p.c[0] as u64 + p.c[1] as u64 + p.c[2] as u64); say(p.d.0 as u64 + p.d.1 as u64); say({ p.a } as u64); say(p.p as usize as u64);
    let q = &p; let P { a, b, c, d: (d, e), .. } = *q; say(a as u64 + b + c[2] as u64 + d as u64 + e as u64);
    let r = &p.a; say(*r as u64); let s = &p.d.0; say(*s as u64);
    let raw = &raw const p.b; say(unsafe { raw.read_unaligned_() });
    let raw = &raw mut p.b; unsafe { *(raw as *mut u8) = 0; } say(p.b & 0xffff); nl();
    say(CP.a as u64 + CP.b as u64 + CP.c as u64 + CP.d); let c = CP; let v = c.b; say(v as u64); let w = &raw const c.d; say(unsafe { *(w as *const u16) } as u64); nl();
    let (u, t) = gen(G(1, 0x1234567u32, 0xabcdefu64)); say(u); say(t as u64); let (u, t) = gen(G(1, (1u8, 2u16), [3u64; 2])); say(u[1] + t.0 as u64 + t.1 as u64); nl();
    let x = 1u8; let a = A16(4); let y = 2u8; let b = A8 { a: 1, b: 2 }; let t = (y, a, x);
    say(addr(&a) % 16); say(addr(&b) % 8); say(addr(&t.1) % 16); say(addr(&AL[1]) % 16); say(AL[2].0 as u64 + t.1.0 as u64 + b.b as u64 + b.a as u64 + x as u64); let f = move || (addr(&a) % 16, y); say(f().0 + f().1 as u64); nl();
    say(pay(Pay::A(70000))); say(pay(Pay::B { x: 3, y: 1 << 33 })); say(pay(Pay::C)); say(payc(&PayC8::A(3))); say(payc(&PayC8::B(4, 5))); say(payc(&PayC8::C)); say(payg(PayG::B(1, 9u64), 2)); say(payg(PayG::A(1), 2u16) as u64); say(match PayCu::B(1, 6) { PayCu::A(x) => x as u64, PayCu::B(x, y) => x as u64 + y as u64, PayCu::C => 0 }); say(match PayC::B(1, 7) { PayC::A(x) => x as u64, PayC::B(x, y) => x as u64 + y as u64, PayC::C => 0 }); nl();
    say(T(5).0 + Tg((), 6u64, []).1); { let d = Pd { a: 1, l: Loud(2), b: 3 }; say(d.a as u64 + d.b as u64); let Pd { b, .. } = d; say(b as u64); } nl();
    let m = module_path!().as_bytes(); for i in 0..m.len() { unsafe { putchar(m[i] as i32); } } nl();
}
#[repr(C)] #[derive(Clone, Copy)] struct A2(u8, u16);
trait ReadU { unsafe fn read_unaligned_(self) -> u64; }
impl ReadU for *const u64 { unsafe fn read_unaligned_(self) -> u64 { let p = self as *const u8; let mut r = 0; for i in 0..8 { r |= (*p.offs(i) as u64) << (8 * i as u64); } r } }
trait Offs { fn offs(self, i: usize) -> Self; }
impl Offs for *const u8 { fn offs(self, i: usize) -> Self { (self as usize + i) as *const u8 } }
