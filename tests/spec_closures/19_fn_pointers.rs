// SPEC 11.4. Fn items and closures without captures as `fn` pointers: in variables, fields, arrays, tuples,
// arguments.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

type Op = fn(i64, i64) -> i64;
#[derive(Clone, Copy)]
struct Cmd {
    key: u8,
    op: Op,
}
#[derive(Clone, Copy)]
enum Act {
    Bin(Op),
    Un(fn(i64) -> i64),
    Stop,
}
struct S {
    n: i64,
}
impl S {
    fn new(n: i64) -> S {
        S { n }
    }
    fn get(&self) -> i64 {
        self.n
    }
    fn set(&mut self, n: i64) {
        self.n = n;
    }
}
struct W(i64);
trait Area {
    fn area(&self) -> i64;
}
impl Area for S {
    fn area(&self) -> i64 {
        self.n * self.n
    }
}
fn add(a: i64, b: i64) -> i64 {
    a + b
}
fn sub(a: i64, b: i64) -> i64 {
    a - b
}
fn id<T>(t: T) -> T {
    t
}
fn neg(a: i64) -> i64 {
    -a
}
fn run(a: Act, x: i64) -> i64 {
    match a {
        Act::Bin(f) => f(x, 2),
        Act::Un(f) => f(x),
        Act::Stop => 0,
    }
}
fn find(t: &[Cmd], key: u8) -> Op {
    for i in 0..t.len() {
        if t[i].key == key {
            return t[i].op;
        }
    }
    |_, _| -1
}
fn twice(f: fn(i64) -> i64, x: i64) -> i64 {
    f(f(x))
}
fn generic<F: Fn(i64) -> i64>(f: F) -> i64 {
    f(5)
}
fn main() {
    let f: fn(i64, i64) -> i64 = add;
    p(f(1, 2));
    let mut g: Op = |a, b| a * b;
    p(g(3, 4));
    g = sub;
    p(g(3, 4));
    g = |a, _| a;
    p(g(3, 4));
    p(core::mem::size_of::<Op>() as i64);
    let table = [
        Cmd { key: b'+', op: add },
        Cmd { key: b'-', op: sub },
        Cmd {
            key: b'*',
            op: |a, b| a * b,
        },
    ];
    p(find(&table, b'+')(7, 8));
    p(find(&table, b'*')(7, 8));
    p(find(&table, b'?')(7, 8));
    p((table[1].op)(7, 8));
    nl();
    let ops: [Op; 3] = [add, sub, |a, b| a / b];
    let mut t = 0;
    for i in 0..ops.len() {
        t = t * 100 + ops[i](20, 5);
    }
    p(t);
    // The common type of different fn items is a pointer.
    let k = p_of(1);
    let h = if k == 1 { neg } else { id };
    p(h(6));
    let h = [neg, id, neg];
    p(h[2](h[1](8)));
    p(run(Act::Bin(add), 5) + run(Act::Un(neg), 1) * 100 + run(Act::Stop, 9));
    p(run(Act::Un(|x| x * 7), 6));
    p(twice(neg, 4));
    p(twice(id, 4));
    p(twice(id::<i64>, 5));
    p(twice(|x| x + 100, 4));
    nl();
    // Methods, trait methods and constructors.
    let mk: fn(i64) -> S = S::new;
    let get: fn(&S) -> i64 = S::get;
    let set: fn(&mut S, i64) = S::set;
    let area: fn(&S) -> i64 = Area::area;
    let mut s = mk(4);
    p(get(&s));
    set(&mut s, 5);
    p(area(&s));
    let w: fn(i64) -> W = W;
    p(w(6).0);
    // A pointer is a value like any other: copied, captured, and it satisfies Fn bounds.
    let c = f;
    p(generic(|x| c(x, x) + f(x, 1)));
    p(generic(h[0]));
    let pair = (neg as fn(i64) -> i64, 3);
    p((pair.0)(pair.1));
    let pp = &pair.0;
    p(pp(9));
    let u: fn() = nl;
    u();
    let e: fn(u8, &[u8], (i64, bool)) -> (i64, usize) = |a, b, c| (a as i64 + c.0, b.len());
    let r = e(1, b"abc", (4, true));
    p(r.0 * 10 + r.1 as i64);
    nl();
}
fn p_of(n: i64) -> i64 {
    n
}
