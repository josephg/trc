// Fn items, fn pointers and constructors as values.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
fn add(a: i64, b: i64) -> i64 {
    a + b
}
fn mul(a: i64, b: i64) -> i64 {
    a * b
}
fn id<T>(t: T) -> T {
    t
}
struct W(i64, u8);
enum E {
    A(i64),
    B(u8, [i64; 3]),
    C,
}
#[derive(Clone, Copy)]
struct Ops {
    f: fn(i64, i64) -> i64,
    name: &'static str,
}
impl W {
    fn get(&self) -> i64 {
        self.0
    }
    fn new(x: i64) -> W {
        W(x, 1)
    }
}
trait Area {
    fn area(&self) -> i64;
    fn unit() -> i64 {
        1
    }
}
impl Area for W {
    fn area(&self) -> i64 {
        self.0 * 2
    }
}
fn area_of<T: Area>() -> fn(&T) -> i64 {
    T::area
}
fn run(f: fn(i64, i64) -> i64, a: i64, b: i64) -> i64 {
    f(a, b)
}
fn gen<F: Fn(i64, i64) -> i64>(f: F) -> i64 {
    f(7, 3)
}
fn map<A, B, F: Fn(A) -> B>(a: A, f: F) -> B {
    f(a)
}
const TABLE: [Ops; 3] = [Ops { f: add, name: "add" }, Ops { f: mul, name: "mul" }, Ops { f: |a, b| a - b, name: "sub" }];
static G: fn(i64, i64) -> i64 = mul;
const N: fn(i64) -> i64 = id::<i64>;
fn pick(i: usize) -> fn(i64, i64) -> i64 {
    match i {
        0 => add,
        1 => mul,
        _ => |a, b| a * 100 + b,
    }
}
fn main() {
    p(run(add, 2, 3));
    p(run(mul, 2, 3));
    p(run(|a, b| a % b, 17, 5));
    let f = add;
    let g: fn(i64, i64) -> i64 = f;
    p(f(1, 2) + g(3, 4));
    p(gen(add) + gen(g) + gen(&f) + gen(&g));
    p((G)(5, 6) + G(1, 1) + N(4));
    nl();
    for i in 0..3 {
        p((TABLE[i].f)(9, 4) + TABLE[i].name.len() as i64);
        p(pick(i)(3, 4));
    }
    nl();
    let ops = [add, mul, add];
    let mut t = 1;
    for i in 0..3 {
        t = ops[i](t, 5);
    }
    p(t);
    let h = if t > 3 { add } else { mul };
    p(h(8, 8));
    let h = match t {
        0 => |x: i64| x,
        _ => |x: i64| x + 1,
    };
    p(h(1));
    nl();
    p(map(5, id));
    p(map(5, id::<i64>));
    p(map(6, W::new).get());
    p(map(&W(8, 1), W::get));
    p(map(W(9, 1), |w| w.0 + w.1 as i64));
    p(map(&W(4, 0), <W as Area>::area) + map(&W(4, 0), Area::area));
    p(area_of::<W>()(&W(3, 0)) + W::unit());
    let e = map(3, E::A);
    let c: fn(u8, [i64; 3]) -> E = E::B;
    for x in 0..3 {
        let e = match x {
            0 => c(3, [4, 5, 6]),
            1 => E::C,
            _ => map(7, E::A),
        };
        p(match e {
            E::A(x) => x,
            E::B(x, y) => x as i64 + y[2],
            E::C => -1,
        });
    }
    if let E::A(x) = e {
        p(x);
    }
    let w = W;
    p(w(5, 6).1 as i64);
    p(core::mem::size_of::<fn()>() as i64);
    p((add as fn(i64, i64) -> i64 == g) as i64);
    p((g as usize != 0) as i64);
    nl();
}
