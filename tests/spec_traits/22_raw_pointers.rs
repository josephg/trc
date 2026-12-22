// SPEC 11.3. `read` and `write` of raw pointers to a parameter with bounds, as containers use them.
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

extern "C" {
    fn malloc(n: usize) -> *mut u8;
}
trait Rank {
    fn rank(&self) -> i64;
    fn less(&self, o: &Self) -> bool {
        self.rank() < o.rank()
    }
}
impl Rank for i64 {
    fn rank(&self) -> i64 {
        *self
    }
}
struct Job {
    id: u8,
    due: i64,
    data: [i64; 3],
}
impl Rank for Job {
    fn rank(&self) -> i64 {
        self.due
    }
    fn less(&self, o: &Job) -> bool {
        // Latest first.
        self.due > o.due
    }
}
struct Heap<T> {
    ptr: *mut T,
    len: usize,
}
impl<T: Rank> Heap<T> {
    fn new(cap: usize) -> Self {
        Heap { ptr: unsafe { malloc(cap * core::mem::size_of::<T>()) } as *mut T, len: 0 }
    }
    fn at(&self, i: usize) -> &T {
        unsafe { &*self.ptr.add(i) }
    }
    fn swap(&mut self, i: usize, j: usize) {
        unsafe {
            let (a, b) = (self.ptr.add(i), self.ptr.add(j));
            let t = a.read();
            a.write(b.read());
            b.write(t);
        }
    }
    fn push(&mut self, t: T) {
        let mut i = self.len;
        unsafe { self.ptr.add(i).write(t) };
        self.len += 1;
        while i > 0 && self.at(i).less(self.at((i - 1) / 2)) {
            self.swap(i, (i - 1) / 2);
            i = (i - 1) / 2;
        }
    }
    fn pop(&mut self) -> T {
        self.len -= 1;
        let n = self.len;
        self.swap(0, n);
        let mut i = 0;
        loop {
            let mut m = i;
            for c in i * 2 + 1..i * 2 + 3 {
                if c < n && self.at(c).less(self.at(m)) {
                    m = c;
                }
            }
            if m == i {
                break;
            }
            self.swap(i, m);
            i = m;
        }
        unsafe { self.ptr.add(n).read() }
    }
}
fn main() {
    let mut h = Heap::new(10);
    for i in 0..10i64 {
        h.push(i * 7 % 10);
    }
    while h.len > 0 {
        p(h.pop());
    }
    nl();
    let mut h = Heap::new(6);
    for i in 0..6u8 {
        h.push(Job { id: i, due: (i as i64 * 5) % 6, data: [i as i64; 3] });
    }
    while h.len > 0 {
        let j = h.pop();
        p(j.id as i64 * 10 + j.data[2]);
    }
    nl();
}
