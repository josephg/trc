// Of `extern "C"` fns too, small integers on the stack included.
use std::mem::transmute;
#[repr(transparent)] #[derive(Clone, Copy)] struct W<T>(T);
#[repr(transparent)] #[derive(Clone, Copy)] struct V<T>((), W<T>, [u8; 0]);
#[repr(C)] #[derive(Clone, Copy)] struct S { a: f32, b: f32 }
#[repr(C)] #[derive(Clone, Copy)] struct L { a: u64, b: f64, c: u8 }
extern "C" fn f(a: W<i8>, b: W<f32>, c: V<u16>, d: V<S>, e: W<L>, g: W<*const u8>) -> W<i16> { println!("{} {} {} {} {} {} {} {}", a.0, b.0, c.1.0, d.1.0.b, e.0.a, e.0.b, e.0.c, g.0.is_null()); W(a.0 as i16 * 3) }
extern "C" fn f_(a: i8, b: f32, c: u16, d: S, e: L, g: *const u8) -> i16 { println!("{} {} {} {} {} {} {} {}", a, b, c, d.a, e.a, e.b, e.c, g.is_null()); -(c as i16) }
extern "C" fn many(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, i: W<i8>, j: W<i16>, k: W<u8>, l: V<bool>, m: W<i32>, n: W<u64>, o: W<f32>) -> V<S> { println!("{}", a + b + c + d + e + f + g + h); println!("{} {} {} {} {} {} {}", i.0, j.0, k.0, l.1.0, m.0, n.0, o.0); V((), W(S { a: 1.5, b: o.0 }), []) }
extern "C" fn many_(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, i: i8, j: i16, k: u8, l: bool, m: i32, n: u64, o: f32) -> S { println!("{}", a + b + c + d + e + f + g + h); println!("{} {} {} {} {} {} {}", i, j, k, l, m, n, o); S { a: 2.5, b: o } }
extern "C" fn dbl(a: W<f64>) -> V<f64> { V((), W(a.0 * 2.0), []) }
extern "C" fn large(a: W<L>) -> V<L> { V((), W(L { a: a.0.a + 1, ..a.0 }), []) }
extern "C" fn gen<T>(a: W<T>, b: V<u8>) -> V<T> { println!("{}", b.1.0); V((), a, []) }
type A = extern "C" fn(W<i8>, W<f32>, V<u16>, V<S>, W<L>, W<*const u8>) -> W<i16>; type B = extern "C" fn(i8, f32, u16, S, L, *const u8) -> i16;
type MA = extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32, W<i8>, W<i16>, W<u8>, V<bool>, W<i32>, W<u64>, W<f32>) -> V<S>; type MB = extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32, i8, i16, u8, bool, i32, u64, f32) -> S;
fn main() {
    let (s, l) = (S { a: 0.5, b: 0.75 }, L { a: 9, b: 1.25, c: 200 });
    println!("{}", f(W(-5), W(1.5), V((), W(60000), []), V((), W(s), []), W(l), W(std::ptr::null())).0);
    unsafe {
        println!("{}", transmute::<A, B>(f)(-5, 1.5, 60000, s, l, &0));
        println!("{}", transmute::<B, A>(f_)(W(-5), W(1.5), V((), W(3), []), V((), W(s), []), W(l), W(&0)).0);
        println!("{}", transmute::<MA, MB>(many)(1, 2, 3, 4, 5, 6, 7, 8, -9, -10, 250, true, -13, 14, 15.5).b);
        println!("{}", transmute::<MB, MA>(many_)(1, 2, 3, 4, 5, 6, 7, 8, W(-9), W(-10), W(250), V((), W(true), []), W(-13), W(14), W(15.5)).1.0.a);
        println!("{}", transmute::<extern "C" fn(W<f64>) -> V<f64>, extern "C" fn(f64) -> f64>(dbl)(1.25));
        println!("{}", transmute::<extern "C" fn(W<L>) -> V<L>, extern "C" fn(L) -> L>(large)(l).a);
        println!("{}", transmute::<extern "C" fn(W<i16>, V<u8>) -> V<i16>, extern "C" fn(i16, u8) -> i16>(gen::<i16>)(-300, 255));
        println!("{}", transmute::<extern "C" fn(W<f32>, V<u8>) -> V<f32>, extern "C" fn(f32, u8) -> f32>(gen::<f32>)(-0.5, 1));
    }
    println!("{} {} {}", gen(W(-7i8), V((), W(3), [])).1.0, gen(W(l), V((), W(4), [])).1.0.c, dbl(W(3.0)).1.0);
}
