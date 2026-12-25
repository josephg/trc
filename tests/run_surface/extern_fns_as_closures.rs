// Fns of any ABI implement the `Fn` traits, since Rust 1.101.
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] struct Foo(i32, i32);
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] struct Big { a: [u64; 5], b: f32 }
#[repr(C)] #[derive(Clone, Copy, Debug, PartialEq)] struct Hfa(f32, f32, f32);
extern "C" fn square(x: Foo) -> Foo { Foo(x.0 * x.1, x.0 - x.1) }
extern "C" fn big(b: Big, h: Hfa, n: u8) -> Big { Big { a: b.a.map(|x| x + n as u64), b: b.b + h.0 + h.1 * h.2 } }
extern "C" fn hfa(x: f32, y: f64) -> Hfa { Hfa(x, y as f32, x * 2.0) }
#[allow(improper_ctypes_definitions)] extern "C" fn fat(s: &str, n: usize) -> &str { &s[n..] }
#[allow(improper_ctypes_definitions)] extern "C" fn gen<T: Copy>(x: T, _: ()) -> (T, T) { (x, x) }
extern "C" fn many(a: u8, b: i16, c: i64, d: i32, e: i8, f: u64, g: u16, h: u8, i: i32, j: u8) -> i64 { a as i64 + b as i64 * 2 + c * 3 + d as i64 * 4 + e as i64 * 5 + f as i64 * 6 + g as i64 * 7 + h as i64 * 8 + i as i64 * 9 + j as i64 * 10 }
extern "system" fn sys(x: i8) -> i8 { -x }
fn by_ref<A, R>(f: &impl Fn(A) -> R, a: A) -> R { f(a) }
fn by_mut<A, R>(f: &mut (impl FnMut(A) -> R + ?Sized), a: A) -> R { f(a) }
fn once<A, R>(f: impl FnOnce(A) -> R, a: A) -> R { f(a) }
fn dynamic(f: &dyn Fn(Foo) -> Foo) -> Foo { f(Foo(2, 3)) }
fn borrowed(f: impl for<'a> Fn(&'a str, usize) -> &'a str) -> String { let s = String::from("abcdef"); f(&s, 2).to_string() }
use std::fmt::Write;
fn main() {
    let mut o = String::new();
    writeln!(o, "{:?} {:?} {:?}", by_ref(&square, Foo(20, 10)), by_mut(&mut square, Foo(21, 9)), once(square, Foo(18, -3))).unwrap();
    let mut p: extern "C" fn(Foo) -> Foo = square;
    writeln!(o, "{:?} {:?} {:?} {:?}", by_ref(&p, Foo(20, 10)), by_mut(&mut p, Foo(21, 9)), once(p, Foo(18, -3)), by_ref(&&&p, Foo(1, 1))).unwrap();
    let mut b: Box<dyn Fn(Foo) -> Foo> = Box::new(square);
    writeln!(o, "{:?} {:?} {:?}", by_ref(&b, Foo(1, 3)), by_mut(&mut *b, Foo(5, 25)), once(b, Foo(9, 2))).unwrap();
    writeln!(o, "{:?} {:?} {:?}", dynamic(&square), dynamic(&p), dynamic(&Box::new(p))).unwrap();
    let v = Big { a: [1, 2, 3, 4, 5], b: 0.5 };
    let f: &dyn Fn(Big, Hfa, u8) -> Big = &big;
    writeln!(o, "{:?}", f(v, Hfa(1.0, 2.0, 3.0), 9)).unwrap();
    let l: Vec<Hfa> = [1.5f32, 2.5].into_iter().zip([3.0f64, 4.0]).map(|(a, b)| (&hfa as &dyn Fn(f32, f64) -> Hfa)(a, b)).collect();
    writeln!(o, "{l:?}").unwrap();
    let q: extern "C" fn(&str, usize) -> &str = fat;
    writeln!(o, "{} {}", borrowed(fat), borrowed(q)).unwrap();
    let g: Box<dyn FnOnce(u8, ()) -> (u8, u8)> = Box::new(gen::<u8>);
    writeln!(o, "{:?} {:?}", g(7, ()), (&gen::<Big> as &dyn Fn(Big, ()) -> (Big, Big))(v, ()).1).unwrap();
    let m: &dyn Fn(u8, i16, i64, i32, i8, u64, u16, u8, i32, u8) -> i64 = &many;
    writeln!(o, "{}", m(1, -2, 3, -4, 5, 6, 7, 8, -9, 10)).unwrap();
    writeln!(o, "{:?}", [1i8, 2, -3].map(sys)).unwrap();
    assert_eq!(o, "Foo(200, 10) Foo(189, 12) Foo(-54, 21)\u{a}Foo(200, 10) Foo(189, 12) Foo(-54, 21) Foo(1, 0)\u{a}Foo(3, -2) Foo(125, -20) Foo(18, 7)\u{a}Foo(6, -1) Foo(6, -1) Foo(6, -1)\u{a}Big { a: [10, 11, 12, 13, 14], b: 7.5 }\u{a}[Hfa(1.5, 3.0, 3.0), Hfa(2.5, 4.0, 5.0)]\u{a}cdef cdef\u{a}(7, 7) Big { a: [1, 2, 3, 4, 5], b: 0.5 }\u{a}183\u{a}[-1, -2, 3]\u{a}");
}
