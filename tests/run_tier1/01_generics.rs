// Tier 1: generic fns/structs/enums, monomorphisation, inherent impls, turbofish, raw containers.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}

extern "C" {
    fn malloc(size: usize) -> *mut u8;
}

#[derive(Clone, Copy)]
enum Maybe<T> {
    Nothing,
    Just(T),
}

#[derive(Clone, Copy)]
struct Pair<A, B> {
    a: A,
    b: B,
}

enum Tree<T> {
    Leaf,
    Node(*mut Tree<T>, T, *mut Tree<T>),
}

struct Buf<T> {
    ptr: *mut T,
    len: usize,
    cap: usize,
}

impl<T: Copy> Maybe<T> {
    fn or(self, d: T) -> T {
        match self {
            Maybe::Just(x) => x,
            Maybe::Nothing => d,
        }
    }
    fn zip<U: Copy>(self, o: Maybe<U>) -> Maybe<Pair<T, U>> {
        match (self, o) {
            (Maybe::Just(a), Maybe::Just(b)) => Maybe::Just(Pair { a, b }),
            _ => Maybe::Nothing,
        }
    }
}

impl<A: Copy, B: Copy> Pair<A, B> {
    fn swap(self) -> Pair<B, A> {
        Pair { a: self.b, b: self.a }
    }
}
// Impl for one instantiation only.
impl Pair<u8, u8> {
    fn sum(&self) -> i64 {
        self.a as i64 + self.b as i64
    }
}

impl<T> Buf<T> {
    fn with_capacity(cap: usize) -> Self {
        Buf { ptr: unsafe { malloc(cap * core::mem::size_of::<T>()) as *mut T }, len: 0, cap }
    }
    fn push(&mut self, v: T) -> bool {
        if self.len == self.cap {
            return false;
        }
        unsafe { self.ptr.add(self.len).write(v) };
        self.len += 1;
        true
    }
    fn get(&self, i: usize) -> Maybe<&T> {
        if i < self.len {
            Maybe::Just(unsafe { &*self.ptr.add(i) })
        } else {
            Maybe::Nothing
        }
    }
}

fn alloc<T>(v: T) -> *mut T {
    unsafe {
        let q = malloc(core::mem::size_of::<T>()) as *mut T;
        q.write(v);
        q
    }
}

fn insert(t: *mut Tree<i64>, v: i64) {
    unsafe {
        match &mut *t {
            Tree::Leaf => *t = Tree::Node(alloc(Tree::Leaf), v, alloc(Tree::Leaf)),
            Tree::Node(l, x, r) => insert(if v < *x { *l } else { *r }, v),
        }
    }
}
fn walk(t: *mut Tree<i64>, depth: i64) -> i64 {
    unsafe {
        match &*t {
            Tree::Leaf => depth,
            Tree::Node(l, x, r) => {
                let a = walk(*l, depth + 1);
                p(*x);
                let b = walk(*r, depth + 1);
                if a > b { a } else { b }
            }
        }
    }
}

fn id<T>(x: T) -> T {
    x
}
fn first<T: Copy>(xs: &[T]) -> Maybe<T> {
    if xs.len() == 0 {
        return Maybe::Nothing;
    }
    Maybe::Just(xs[0])
}
fn none<T>() -> Maybe<T> {
    Maybe::Nothing
}

fn main() {
    p(id(5));
    p(id::<u8>(6) as i64);
    p(id(id::<fn(i64) -> i64>(id::<i64>)(7)));
    p(first(&[9i64, 8]).or(0));
    p(first::<u16>(&[]).or(3) as i64);
    p(none().or(12));
    nl();
    let z = Maybe::Just(1u8).zip(Maybe::Just(-2i64)).or(Pair { a: 0, b: 0 }).swap();
    p(z.a);
    p(z.b as i64);
    p(Pair { a: 250, b: 10 }.sum());
    nl();
    let mut b = Buf::with_capacity(3); // T inferred from push
    for i in 0..5 {
        p(b.push(Pair { a: i, b: i as u8 as char }) as i64);
    }
    match b.get(2) {
        Maybe::Just(q) => p(q.a + q.b as i64),
        Maybe::Nothing => p(-1),
    }
    if let Maybe::Nothing = b.get(3) {
        p(-1);
    }
    nl();
    let root = alloc(Tree::Leaf);
    let xs = [5, 2, 8, 1, 9, 3, 7];
    for i in 0..xs.len() {
        insert(root, xs[i]);
    }
    p(walk(root, 0));
    nl();
}
