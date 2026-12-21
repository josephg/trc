// Raw pointers, malloc/free, linked list, growable vector, pointer casts.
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
    fn free(ptr: *mut u8);
}

struct Node {
    val: i64,
    next: *mut Node,
}

struct List {
    head: *mut Node,
    len: usize,
}

impl List {
    fn new() -> List {
        List { head: 0 as *mut Node, len: 0 }
    }
    fn push(&mut self, val: i64) {
        unsafe {
            let n = malloc(core::mem::size_of::<Node>()) as *mut Node;
            *n = Node { val, next: self.head };
            self.head = n;
        }
        self.len += 1;
    }
    fn reverse(&mut self) {
        let mut prev = 0 as *mut Node;
        let mut cur = self.head;
        while !cur.is_null() {
            unsafe {
                let next = (*cur).next;
                (*cur).next = prev;
                prev = cur;
                cur = next;
            }
        }
        self.head = prev;
    }
    fn show(&self) {
        let mut cur = self.head;
        while !cur.is_null() {
            unsafe {
                p((*cur).val);
                cur = (*cur).next;
            }
        }
        nl();
    }
    fn clear(&mut self) {
        while !self.head.is_null() {
            unsafe {
                let next = (*self.head).next;
                free(self.head as *mut u8);
                self.head = next;
            }
        }
        self.len = 0;
    }
}

static FALLBACK: i32 = -1;

struct Vec32 {
    ptr: *mut i32,
    len: usize,
    cap: usize,
}

impl Vec32 {
    fn new() -> Vec32 {
        Vec32 { ptr: 0 as *mut i32, len: 0, cap: 0 }
    }
    fn push(&mut self, v: i32) {
        if self.len == self.cap {
            let cap = if self.cap == 0 { 4 } else { self.cap * 2 };
            unsafe {
                let np = malloc(cap * 4) as *mut i32;
                for i in 0..self.len {
                    *np.add(i) = *self.ptr.add(i);
                }
                if self.cap != 0 {
                    free(self.ptr as *mut u8);
                }
                self.ptr = np;
            }
            self.cap = cap;
        }
        unsafe {
            *self.ptr.add(self.len) = v;
        }
        self.len += 1;
    }
    fn at(&self, i: usize) -> &i32 {
        if i >= self.len {
            return &FALLBACK;
        }
        unsafe { &*self.ptr.add(i) }
    }
}

unsafe fn poke(q: *mut i64, v: i64) {
    *q = v;
}

fn main() {
    let mut l = List::new();
    for i in 0..6 {
        l.push(i * i);
    }
    l.show();
    l.reverse();
    l.show();
    p(l.len as i64);
    l.clear();
    p(l.len as i64);
    p(l.head.is_null() as i64);
    nl();

    let mut v = Vec32::new();
    for i in 0..1000 {
        v.push(i * 3);
    }
    let mut t = 0i64;
    for i in 0..v.len {
        t += *v.at(i) as i64;
    }
    p(t);
    p(v.cap as i64);
    p(*v.at(5000) as i64);
    nl();

    let mut x = 5i64;
    let q = &mut x as *mut i64;
    unsafe {
        poke(q, 0x0102_0304_0506_0708);
        let bytes = q as *const u8;
        p(*bytes as i64); // little endian
        p(*bytes.add(7) as i64);
        *(q as *mut u16) = 0xffff;
        let r = &mut *q;
        *r -= 1;
    }
    p(x);
    let c: *const i64 = &x;
    p((c as usize == q as usize) as i64);
    p((c as usize % 8) as i64);
    nl();
}
