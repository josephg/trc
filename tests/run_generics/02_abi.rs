// Values of parameter type cross calls in every register class, on the stack, and through nesting.
extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn pu(n: u64) { if n >= 10 { pu(n / 10); } put(b'0' + (n % 10) as u8); }
fn p(n: i64) { if n < 0 { put(b'-'); pu((n as u64).wrapping_neg()); } else { pu(n as u64); } put(b' '); }
#[derive(Clone, Copy)]
struct Big { a: i64, b: i64, c: i64 }
#[derive(Clone, Copy)]
struct Tiny(u8);
#[derive(Clone, Copy)]
enum E { A = 3, B = 9 }
#[derive(Clone, Copy)]
enum Opt<T> { None, Some(T) }
#[derive(Clone, Copy)]
struct Two<A, B> { x: A, y: B, n: u16 }
fn id<T>(x: T) -> T { x }
fn twice<T>(x: T) -> T { id(id(x)) }
fn second<A, B>(_a: A, b: B) -> B { b }
fn many<A: Copy, B: Copy>(a: A, b: B, c: A, d: B, e: A, f: B, g: A, h: B, i: A, j: B) -> Two<B, A> {
    let _ = (a, b, c, d, e, f, g, h);
    Two { y: i, x: j, n: 7 }
}
fn pick<T: Copy>(c: bool, a: T, b: T) -> T { if c { a } else { b } }
fn swap<T: Copy>(a: &mut T, b: &mut T) { let t = *a; *a = *b; *b = t; }
fn tup<A, B>(a: A, b: B) -> (B, A) { (b, a) }
fn arr<T: Copy>(x: T) -> [T; 3] { [x; 3] }
fn last<T: Copy>(xs: &[T]) -> Opt<T> { if xs.len() == 0 { Opt::None } else { Opt::Some(xs[xs.len() - 1]) } }
fn size<T>() -> usize { core::mem::size_of::<Two<T, u8>>() + core::mem::size_of::<T>() }
fn count<T: Copy>(x: T, n: u32) -> u64 { if n == 0 { core::mem::size_of::<T>() as u64 } else { 1 + count(x, n - 1) } }
impl<T: Copy> Opt<T> {
    fn get(&self, d: T) -> T { match self { Opt::Some(x) => *x, Opt::None => d } }
    fn set(&mut self, v: T) -> bool { match self { Opt::Some(x) => { *x = v; true } _ => { *self = Self::Some(v); false } } }
    fn with<U: Copy>(self, u: U) -> Opt<Two<T, U>> { match self { Self::Some(x) => Opt::Some(Two { x, y: u, n: 1 }), Self::None => Opt::None } }
}
fn main() {
    p(twice(5i8) as i64); p(twice(-5i8) as i64); p(twice(true) as i64); p(twice('x') as i64);
    p(twice(E::B) as i64); p(twice(Tiny(8)).0 as i64); p(twice(Big { a: 1, b: 2, c: -3 }).c);
    p(twice("hello").len() as i64); p(twice(&[1u16, 2, 3][1..]).len() as i64);
    twice(()); p(second((), 4u8) as i64); second("ab", ());
    put(b'\n');
    let m = many(1u8, "a", 2, "bc", 3, "d", 4, "e", 5, "fghi"); p(m.x.len() as i64); p(m.y as i64); p(m.n as i64);
    let m = many(Big { a: 1, b: 2, c: 3 }, (), Big { a: 4, b: 5, c: 6 }, (), Big { a: 4, b: 5, c: 6 }, (), Big { a: 4, b: 5, c: 6 }, (), Big { a: 7, b: 8, c: 9 }, ()); p(m.y.b);
    let m = many((), -1i16, (), -2, (), -3, (), -4, (), -5); p(m.x as i64);
    put(b'\n');
    p(pick(true, 1u64, 2) as i64); p(pick(false, "one", "three").len() as i64); p(pick(false, E::A, E::B) as i64);
    let (mut a, mut b) = (3u8, 200u8); swap(&mut a, &mut b); p(a as i64); p(b as i64);
    let (mut a, mut b) = ("x", "yz"); swap(&mut a, &mut b); p(a.len() as i64); p(b.len() as i64);
    let t = tup(1u8, Big { a: 10, b: 20, c: 30 }); p(t.0.b); p(t.1 as i64);
    p(arr(-7i32)[2] as i64); p(arr(Big { a: 1, b: 2, c: 3 })[1].c); p(arr("four")[0].len() as i64);
    put(b'\n');
    p(last(&[1u8, 2, 77]).get(0) as i64); p(last::<i64>(&[]).get(-9)); p(last(&["a", "bcd"][..]).get("").len() as i64);
    let mut o = Opt::None; p(o.set(3u16) as i64); p(o.set(4) as i64); p(o.get(0) as i64);
    p(o.with(-1i8).with("zz").get(Two { x: Two { x: 0, y: 0, n: 0 }, y: "", n: 0 }).y.len() as i64);
    p(size::<u8>() as i64); p(size::<u64>() as i64); p(size::<&str>() as i64); p(size::<Big>() as i64);
    p(count(1u8, 5) as i64); p(count(Big { a: 0, b: 0, c: 0 }, 3) as i64); p(count((), 2) as i64);
    put(b'\n');
}
