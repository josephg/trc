// Arrays and structs that are passed on as a whole, or are taken apart later, or written again on some way.
use std::hint::black_box as b;
use std::mem::MaybeUninit;

#[derive(Clone, Copy, Debug, PartialEq)] struct S { a: u64, b: u64, c: u32, d: u32 }
#[derive(Clone, Copy, Debug)] struct Nest { s: S, t: [u32; 6], f: f32 }
#[inline(never)] fn map(a: [u32; 8]) -> [u32; 8] { a.map(|x| x + 1) }
#[inline(never)] fn wider(a: [u8; 9]) -> [u64; 9] { a.map(|x| x as u64 * 3) }
#[inline(never)] fn from_fn() -> [u32; 8] { std::array::from_fn(|i| i as u32 * 3) }
#[inline(never)] fn texts(a: [u32; 3]) -> [String; 3] { a.map(|x| format!("<{x}>")) }
#[inline(never)] fn each(a: &[String; 3]) -> [usize; 3] { a.each_ref().map(|x| x.len()) }
#[inline(never)] fn whole(p: &S) -> S { let x = *p; let y = x; let z = y; z }
#[inline(never)] fn part_late(p: &S) -> u64 { let x = *p; let y = x; let z = y; z.a + z.c as u64 }
#[inline(never)] fn again(p: &S, c: bool) -> u64 { let mut x = S { a: 1, b: 2, c: 3, d: 4 }; let y = *p; if c { x = y; } x.a * 100 + x.d as u64 }
#[inline(never)] fn turns(p: &[S], n: usize) -> u64 { let mut x = S { a: 1, b: 2, c: 3, d: 4 }; let mut s = 0; for i in 0..n { s = s * 3 + x.a + x.d as u64; let y = p[i % p.len()]; x = y; } s + x.b }
#[inline(never)] fn swaps(p: &mut [S], n: usize) -> u64 { let (mut x, mut y) = (p[0], p[1]); for i in 0..n { let t = x; x = y; y = t; x.a += i as u64; } p[0] = x; p[1] = y; x.b + y.a }
#[inline(never)] fn some(p: Option<S>) -> Option<S> { let x = p; match x { Some(s) if s.a > 3 => Some(s), Some(s) => Some(S { a: 0, ..s }), None => None } }
#[inline(never)] fn nested(p: &Nest) -> (Nest, u32) { let mut x = *p; let y = x.s; x.s = S { a: y.b, ..y }; x.t[2] += 1; let z = x; (z, z.t[2] + y.c) }
#[inline(never)] fn into(p: &mut Nest, s: &S, t: [u32; 6]) { let u = *s; let v = t; p.s = u; p.t = v; }
#[inline(never)] fn small_unions(x: u32, y: u8) -> (u32, u8, [u16; 4]) { let m = MaybeUninit::new(x); let n = m; let o = MaybeUninit::new(y); let q = o; let mut a = [MaybeUninit::<u16>::uninit(); 4]; for (i, z) in a.iter_mut().enumerate() { *z = MaybeUninit::new(x as u16 + i as u16); } unsafe { (n.assume_init(), q.assume_init(), a.map(|z| z.assume_init())) } }
#[inline(never)] fn read_after(x: u32) -> u32 { let mut m = MaybeUninit::new(x); let n = m; m.write(9); unsafe { n.assume_init() + m.assume_init() } }
#[inline(never)] fn sorted(mut v: [S; 5]) -> [S; 5] { for i in 1..5 { let mut j = i; while j > 0 && v[j - 1].a > v[j].a { v.swap(j - 1, j); j -= 1; } } v }

fn main() {
    let s = |a| S { a, b: a + 1, c: 7, d: 8 };
    println!("{:?} {:?} {:?} {:?}", map(b([1; 8])), wider(b([1, 2, 3, 4, 5, 6, 7, 8, 255])), from_fn(), texts(b([1, 20, 300])));
    println!("{:?} {:?} {} {} {}", each(b(&texts([1, 22, 333]))), whole(b(&s(5))), part_late(b(&s(6))), again(b(&s(7)), b(true)), again(b(&s(7)), b(false)));
    println!("{} {} {}", turns(b(&[s(1), s(5)]), b(5)), turns(b(&[s(1)]), b(0)), turns(b(&[s(1)]), b(1)));
    let mut p = [s(1), s(50)]; println!("{} {p:?}", swaps(b(&mut p), b(5)));
    println!("{:?} {:?} {:?}", some(b(Some(s(9)))), some(b(Some(s(1)))), some(b(None)));
    let mut n = Nest { s: s(3), t: [1, 2, 3, 4, 5, 6], f: 1.5 }; println!("{:?}", nested(b(&n))); into(b(&mut n), b(&s(77)), b([9; 6])); println!("{n:?}");
    println!("{:?} {} {:?}", small_unions(b(70000), b(3)), read_after(b(4)), sorted(b([s(5), s(3), s(9), s(1), s(4)])));
}
