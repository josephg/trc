// SPEC 11.5. Drop impls of generic types: boxes, vectors, shared pointers, lists over malloc.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

extern "C" {
    fn malloc(size: usize) -> *mut u8;
    fn free(ptr: *mut u8);
}
struct Own<T> {
    ptr: *mut T,
}
impl<T> Own<T> {
    fn new(v: T) -> Own<T> {
        unsafe {
            let ptr = malloc(core::mem::size_of::<T>() + 1) as *mut T;
            ptr.write(v);
            Own { ptr }
        }
    }
    fn get(&self) -> &T {
        unsafe { &*self.ptr }
    }
    fn get_mut(&mut self) -> &mut T {
        unsafe { &mut *self.ptr }
    }
}
impl<T> Drop for Own<T> {
    fn drop(&mut self) {
        put(b'(');
        unsafe {
            self.ptr.read();
            free(self.ptr as *mut u8);
        }
        put(b')');
    }
}
struct List<T> {
    ptr: *mut T,
    len: usize,
    cap: usize,
}
impl<T> List<T> {
    fn new() -> List<T> {
        List { ptr: 0 as *mut T, len: 0, cap: 0 }
    }
    fn push(&mut self, v: T) {
        if self.len == self.cap {
            let cap = self.cap * 2 + 2;
            unsafe {
                let ptr = malloc(cap * core::mem::size_of::<T>() + 1) as *mut T;
                for i in 0..self.len {
                    ptr.add(i).write(self.ptr.add(i).read());
                }
                if self.cap > 0 {
                    free(self.ptr as *mut u8);
                }
                self.ptr = ptr;
            }
            self.cap = cap;
        }
        unsafe {
            self.ptr.add(self.len).write(v);
        }
        self.len += 1;
    }
    fn at(&self, i: usize) -> &T {
        if i >= self.len {
            put(b'?');
        }
        unsafe { &*self.ptr.add(i) }
    }
    fn set(&mut self, i: usize, v: T) {
        unsafe {
            *self.ptr.add(i) = v;
        }
    }
    fn pop(&mut self) -> Opt<T> {
        if self.len == 0 {
            return Opt::None;
        }
        self.len -= 1;
        Opt::Some(unsafe { self.ptr.add(self.len).read() })
    }
}
impl<T> Drop for List<T> {
    fn drop(&mut self) {
        put(b'[');
        let mut i = 0;
        while i < self.len {
            unsafe {
                self.ptr.add(i).read();
            }
            i += 1;
        }
        if self.cap > 0 {
            unsafe { free(self.ptr as *mut u8) }
        }
        put(b']');
    }
}
enum Opt<T> {
    None,
    Some(T),
}
// A counted pointer.
struct Cell<T> {
    count: usize,
    v: T,
}
struct Rc<T> {
    ptr: *mut Cell<T>,
}
impl<T> Rc<T> {
    fn new(v: T) -> Rc<T> {
        unsafe {
            let ptr = malloc(core::mem::size_of::<Cell<T>>()) as *mut Cell<T>;
            ptr.write(Cell { count: 1, v });
            Rc { ptr }
        }
    }
    fn share(&self) -> Rc<T> {
        unsafe {
            (*self.ptr).count += 1;
        }
        Rc { ptr: self.ptr }
    }
    fn get(&self) -> &T {
        unsafe { &(*self.ptr).v }
    }
}
impl<T> Drop for Rc<T> {
    fn drop(&mut self) {
        unsafe {
            (*self.ptr).count -= 1;
            put(b'-');
            if (*self.ptr).count == 0 {
                self.ptr.read();
                free(self.ptr as *mut u8);
            }
        }
    }
}
// A recursive type.
struct Node {
    d: D,
    next: Opt<Own<Node>>,
}
fn chain(n: i64) -> Opt<Own<Node>> {
    if n == 0 {
        Opt::None
    } else {
        Opt::Some(Own::new(Node { d: D(n), next: chain(n - 1) }))
    }
}
struct Tree {
    n: i64,
    kids: List<Tree>,
}
impl Drop for Tree {
    fn drop(&mut self) {
        p(self.n);
    }
}
fn tree(n: i64, depth: i64) -> Tree {
    let mut kids = List::new();
    for i in 0..depth {
        kids.push(tree(n * 10 + i, depth - 1));
    }
    Tree { n, kids }
}
fn main() {
    {
        let mut a = Own::new(D(1));
        *a.get_mut() = D(2);
        let b = Own::new(Own::new(D(3)));
        let _c = Own::new(4u8);
        p(a.get().0 + b.get().get().0);
    }
    nl();
    {
        let mut v = List::new();
        for i in 0..5 {
            v.push(D(i));
        }
        v.set(1, D(10));
        if let Opt::Some(d) = v.pop() {
            p(d.0);
        }
        v.pop();
        put(b'.');
        p(v.at(1).0);
        let mut n = List::new();
        n.push(1i64);
        n.push(2);
        n.push(3);
        p(*n.at(2));
        let mut l = List::new();
        l.push(n);
        l.push(List::new());
    }
    nl();
    {
        let a = Rc::new(D(20));
        let b = a.share();
        {
            let _c = b.share();
        }
        let l = Own::new((b, a.share()));
        p(l.get().0.get().0);
        put(b'.');
    }
    nl();
    {
        let c = chain(3);
        if let Opt::Some(o) = &c {
            p(o.get().d.0);
        }
        let _t = tree(1, 2);
    }
    nl();
}
