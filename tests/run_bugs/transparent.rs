// Transparent structs travel as their field: fn pointers, results, generics, closures, constants, `dyn`, `clone`.
use std::marker::PhantomData;
use std::mem::transmute;
use std::ptr::NonNull;
#[repr(transparent)] #[derive(Clone, Copy)] struct W<T>(T);
#[repr(transparent)] #[derive(Clone, Copy)] struct Z<T> { a: (), t: T, p: PhantomData<u64>, e: [u8; 0] }
#[repr(transparent)] struct Fat<'a>((), &'a str);
#[repr(transparent)] struct Deep<T>(Z2, W<Z1<T>>);
#[repr(transparent)] struct Z1<T>(PhantomData<T>, T);
struct Z2;
#[repr(transparent)] struct Nil(());
#[repr(transparent)] struct Big([u64; 4]);
#[repr(transparent)] struct Wide(i128);
#[repr(transparent)] struct Pair((u8, u32));
fn nn(p: NonNull<()>, a: i32, q: NonNull<i32>) -> i32 { unsafe { *p.cast::<i32>().as_ptr() + a * *q.as_ptr() } }
fn raw(p: *const i32, a: i32, q: &i32) -> i32 { unsafe { *p * 1000 + a * *q } }
fn ret_nn(p: &i32) -> NonNull<i32> { NonNull::from(p) }
fn ret_ref(p: &i32) -> &i32 { p }
fn small(a: W<u8>, b: W<i16>, c: W<bool>, d: W<char>) -> W<i8> { println!("{} {} {} {}", a.0, b.0, c.0, d.0); W(-(a.0 as i8)) }
fn small_(a: u8, b: i16, c: bool, d: char) -> i8 { println!("{a} {b} {c} {d}"); b as i8 }
fn fl(a: W<f32>, b: Z<f64>) -> W<f64> { W(a.0 as f64 * 2.0 + b.t) }
fn fl_(a: f32, b: f64) -> f64 { a as f64 * 3.0 - b }
fn fat(f: Fat, n: usize) -> Fat { Fat((), &f.1[n..]) }
fn fat_(f: &str, n: usize) -> &str { &f[..n] }
fn deep(d: Deep<u32>, x: Nil, y: u32) -> Deep<u32> { let _ = x; Deep(Z2, W(Z1(PhantomData, d.1.0.1 + y))) }
fn deep_(d: u32, _: (), y: u32) -> u32 { d * y }
fn big(b: Big, w: Wide, p: Pair) -> Wide { Wide(b.0[3] as i128 * w.0 + p.0.1 as i128) }
fn big_(b: [u64; 4], w: i128, p: (u8, u32)) -> i128 { b[0] as i128 - w + p.0 as i128 }
fn gen<T>(a: T, b: W<T>, c: Z<T>) -> [T; 3] { [a, b.0, c.t] }
fn wrap<T>(t: T) -> Z<W<T>> { Z { a: (), t: W(t), p: PhantomData, e: [] } }
fn many(a: W<u64>, b: Fat, c: W<u8>, d: W<u64>, e: Fat, f: W<i32>, g: W<u64>, h: Fat, i: W<i16>) -> u64 { a.0 + b.1.len() as u64 * 10 + c.0 as u64 * 100 + d.0 + e.1.len() as u64 + f.0 as u64 + g.0 + h.1.len() as u64 * 7 + i.0 as u64 }
fn many_(a: u64, b: &str, c: u8, d: u64, e: &str, f: i32, g: u64, h: &str, i: i16) -> u64 { a + b.len() as u64 + c as u64 + d + e.len() as u64 * 5 + f as u64 + g + h.len() as u64 + i as u64 * 9 }
const fn cf(w: W<u32>, n: Nil, f: Fat<'static>) -> W<usize> { let _ = n; W(w.0 as usize + f.1.len()) }
const C: W<usize> = cf(W(4), Nil(()), Fat((), "abc"));
const fn cg<T: Copy>(w: Z<T>, k: W<u8>) -> (Z<T>, W<u8>) { (w, W(k.0 + 1)) }
const D: (Z<&'static str>, W<u8>) = cg(Z { a: (), t: "const", p: PhantomData, e: [] }, W(6));
struct P2(u8, &'static str);
struct N(i32);
impl Clone for N { fn clone(&self) -> N { print!("<{}>", self.0); N(self.0 + 1) } }
#[derive(Clone, Copy, PartialEq, Debug)] struct Loud;
struct Say; impl Clone for Say { fn clone(&self) -> Say { print!("<say>"); Say } }
#[repr(transparent)] struct M(i32);
impl Clone for M { fn clone(&self) -> M { print!("<m{}>", self.0); M(self.0 * 2) } }
#[repr(transparent)] #[derive(Clone)] struct MM(Say, M);
#[repr(transparent)] struct FF<'a>(&'a str);
impl<'a> Clone for FF<'a> { fn clone(&self) -> FF<'a> { FF(&self.0[1..]) } }
#[repr(transparent)] #[derive(Clone)] struct F2<'a>(FF<'a>);
#[derive(Clone)] struct All<'a> { a: u8, m: MM, f: F2<'a>, n: N, v: [M; 2], t: (F2<'a>, W<u8>) }
struct Drp(i32); impl Drop for Drp { fn drop(&mut self) { print!("[drop {}]", self.0); } }
#[repr(transparent)] struct DW(Drp);
fn eat(d: DW, r: W<Drp>) -> DW { print!("{} ", r.0 .0); d }
trait Tr { fn go(&self, a: W<u16>, f: Fat<'_>) -> Z<u32>; fn end(self: Box<Self>, w: W<&str>) -> Fat<'static>; }
impl Tr for i32 { fn go(&self, a: W<u16>, f: Fat<'_>) -> Z<u32> { Z { a: (), t: *self as u32 + a.0 as u32 + f.1.len() as u32, p: PhantomData, e: [] } } fn end(self: Box<Self>, w: W<&str>) -> Fat<'static> { println!("{} {}", self, w.0); Fat((), "end") } }
fn call<A, R>(f: impl Fn(W<A>, Nil) -> R, a: A) -> R { f(W(a), Nil(())) }
fn main() {
    let (x, y) = (7, 5);
    unsafe {
        println!("{}", nn(NonNull::from(&x).cast(), 3, NonNull::from(&y)));
        println!("{}", transmute::<fn(NonNull<()>, i32, NonNull<i32>) -> i32, fn(&i32, i32, *const i32) -> i32>(nn)(&x, 3, &y));
        println!("{}", transmute::<fn(*const i32, i32, &i32) -> i32, fn(NonNull<()>, i32, NonNull<i32>) -> i32>(raw)(NonNull::from(&x).cast(), 2, NonNull::from(&y)));
        println!("{}", transmute::<fn(&i32) -> NonNull<i32>, fn(&i32) -> &i32>(ret_nn)(&x));
        println!("{}", *transmute::<fn(&i32) -> &i32, fn(NonNull<i32>) -> NonNull<i32>>(ret_ref)(NonNull::from(&y)).as_ptr());
        println!("{}", transmute::<fn(W<u8>, W<i16>, W<bool>, W<char>) -> W<i8>, fn(u8, i16, bool, char) -> i8>(small)(200, -3, true, 'x'));
        println!("{}", transmute::<fn(u8, i16, bool, char) -> i8, fn(W<u8>, W<i16>, W<bool>, W<char>) -> W<i8>>(small_)(W(255), W(-7), W(false), W('é')).0);
        println!("{} {}", transmute::<fn(W<f32>, Z<f64>) -> W<f64>, fn(f32, f64) -> f64>(fl)(1.5, 0.25), transmute::<fn(f32, f64) -> f64, fn(W<f32>, W<f64>) -> Z<f64>>(fl_)(W(1.5), W(0.25)).t);
        println!("{} {}", transmute::<fn(Fat, usize) -> Fat, fn(&str, usize) -> &str>(fat)("hello", 2), transmute::<fn(&str, usize) -> &str, fn(Fat, usize) -> Fat>(fat_)(Fat((), "hello"), 2).1);
        println!("{} {}", transmute::<fn(Deep<u32>, Nil, u32) -> Deep<u32>, fn(u32, (), u32) -> u32>(deep)(40, (), 2), transmute::<fn(u32, (), u32) -> u32, fn(Deep<u32>, Nil, u32) -> Deep<u32>>(deep_)(Deep(Z2, W(Z1(PhantomData, 40))), Nil(()), 2).1.0.1);
        println!("{} {}", transmute::<fn(Big, Wide, Pair) -> Wide, fn([u64; 4], i128, (u8, u32)) -> i128>(big)([1, 2, 3, 4], -(1 << 70), (1, 2)), transmute::<fn([u64; 4], i128, (u8, u32)) -> i128, fn(Big, Wide, Pair) -> Wide>(big_)(Big([1, 2, 3, 4]), Wide(1 << 70), Pair((1, 2))).0);
        println!("{:?} {:?}", transmute::<fn(u8, W<u8>, Z<u8>) -> [u8; 3], fn(W<u8>, u8, u8) -> [u8; 3]>(gen::<u8>)(W(1), 2, 3), transmute::<fn(&'static str, W<&'static str>, Z<&'static str>) -> [&'static str; 3], fn(&'static str, &'static str, &'static str) -> [&'static str; 3]>(gen::<&str>)("a", "bc", "d"));
        println!("{} {}", transmute::<fn(&'static str) -> Z<W<&'static str>>, fn(&'static str) -> &'static str>(wrap::<&str>)("wrap"), transmute::<fn(i64) -> Z<W<i64>>, fn(i64) -> i64>(wrap::<i64>)(-9));
        println!("{} {}", transmute::<fn(W<u64>, Fat, W<u8>, W<u64>, Fat, W<i32>, W<u64>, Fat, W<i16>) -> u64, fn(u64, &str, u8, u64, &str, i32, u64, &str, i16) -> u64>(many)(1, "ab", 3, 4, "e", 6, 7, "hij", 9), transmute::<fn(u64, &str, u8, u64, &str, i32, u64, &str, i16) -> u64, fn(W<u64>, Fat, W<u8>, W<u64>, Fat, W<i32>, W<u64>, Fat, W<i16>) -> u64>(many_)(W(1), Fat((), "ab"), W(3), W(4), Fat((), "e"), W(6), W(7), Fat((), "hij"), W(9)));
    }
    println!("{} {} {} {}", C.0, D.0.t, D.1.0, gen(P2(1, "a"), W(P2(2, "b")), Z { a: (), t: P2(3, "c"), p: PhantomData, e: [] })[1].1);
    let a = All { a: 1, m: MM(Say, M(3)), f: F2(FF("first")), n: N(8), v: [M(4), M(5)], t: (F2(FF("second")), W(9)) };
    let b = a.clone(); println!(" {} {} {} {} {} {} {} {}", b.a, b.m.1.0, b.f.0.0, b.n.0, b.v[0].0, b.v[1].0, b.t.0.0.0, b.t.1.0);
    let v = [F2(FF("xyz")), F2(FF("uvw"))].clone(); println!("{} {}", v[0].0.0, v[1].0.0);
    let r = eat(DW(Drp(1)), W(Drp(2))); println!(" {}", r.0 .0); drop(r); println!();
    let t: Box<dyn Tr> = Box::new(30); println!("{}", t.go(W(4), Fat((), "four")).t); println!("{}", t.end(W("w")).1);
    let k = 3; let u = 3usize; println!("{} {}", call(|w: W<i32>, _| W(w.0 * k), 5).0, call(|w: W<&str>, _| Fat((), &w.0[u..]).1.len(), "closure"));
    let c: Box<dyn Fn(W<&'static str>, W<u8>) -> Fat<'static>> = Box::new(move |s, n| Fat((), &s.0[n.0 as usize + u..])); println!("{}", c(W("dyn closure"), W(1)).1);
    let _ = Loud;
}
