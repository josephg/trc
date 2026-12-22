// Receivers of every shape, names shared with builtin methods, evaluation order around trait calls.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

pub mod shapes {
    pub trait Len {
        fn len(&self) -> u64;
        fn add(&mut self, n: usize) -> &mut Self;
        fn wrapping_add(self, o: u64) -> u64;
        fn read(&self) -> u64 {
            self.len() + 1
        }
        fn is_null(&self) -> bool {
            self.len() == 0
        }
    }
    pub mod deep {
        pub trait Deep: super::Len + crate::Root {
            fn deep(&self) -> u64 {
                self.len() * 100 + self.root()
            }
        }
        impl Deep for crate::L {}
    }
    impl Len for super::L {
        fn len(&self) -> u64 {
            self.n
        }
        fn add(&mut self, n: usize) -> &mut Self {
            self.n += n as u64;
            self
        }
        fn wrapping_add(self, o: u64) -> u64 {
            self.n - o
        }
    }
    impl Len for [u8; 3] {
        fn len(&self) -> u64 {
            33
        }
        fn add(&mut self, n: usize) -> &mut Self {
            self[0] += n as u8;
            self
        }
        fn wrapping_add(self, o: u64) -> u64 {
            self[0] as u64 + o
        }
    }
    impl Len for *const u8 {
        fn len(&self) -> u64 {
            44
        }
        fn add(&mut self, _: usize) -> &mut Self {
            self
        }
        fn wrapping_add(self, o: u64) -> u64 {
            o
        }
    }
}
pub trait Root {
    fn root(&self) -> u64 {
        9
    }
}
pub struct L {
    n: u64,
}
impl Root for L {}
use shapes::deep::Deep;
use shapes::Len;

struct Holder {
    l: L,
    a: [L; 2],
}
const K: L = L { n: 70 };
static mut M: L = L { n: 80 };

fn mk(n: u64) -> L {
    L { n }
}
fn by_mut<T: Len>(t: &mut T) -> u64 {
    t.add(2);
    t.add(1).add(1);
    (*t).add(3);
    let r = &mut *t;
    r.add(5);
    let n = t.len();
    helper(t) + n
}
fn helper<T: Len>(t: &mut T) -> u64 {
    let c: &T = t;
    c.len() * 1000
}
fn through<T: Len + Deep>(t: &&T, k: u64) -> u64
where
    T: Root,
{
    t.len() + t.deep() + if t.is_null() { 1 } else { k }
}

trait Seq {
    fn seq(self, a: u64, b: u64) -> u64;
    fn next(&mut self) -> u64;
}
#[derive(Clone, Copy)]
struct Ctr(u64);
impl Seq for Ctr {
    fn seq(self, a: u64, b: u64) -> u64 {
        self.0 * 10000 + a * 100 + b
    }
    fn next(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}
impl Seq for u64 {
    fn seq(self, a: u64, b: u64) -> u64 {
        self * 10000 + a * 100 + b
    }
    fn next(&mut self) -> u64 {
        *self += 1;
        *self
    }
}
fn order<T: Seq + Copy>(mut t: T, mut u: u64) -> u64 {
    let a = t.seq(t.next(), t.next());
    let b = u.seq(u.next(), {
        u = 50;
        u.next()
    });
    let mut s = 0;
    while u < 55 {
        s += t.seq(u, u.next());
        u += 1;
    }
    a + b + s + t.next() + u
}

fn main() {
    let mut h = Holder { l: mk(1), a: [mk(2), mk(3)] };
    line(h.l.len());
    line(h.a[1].len() + h.a[0].read());
    h.a[1].add(5).add(6);
    line(h.a[1].len());
    line(mk(7).len() + mk(8).wrapping_add(1));
    line(K.len());
    K.add(3);
    line(K.len());
    unsafe {
        M.add(4);
        line(M.len());
    }
    line(by_mut(&mut h.l));
    line(h.l.len());
    line(through(&&h.l, 5));
    line({ &mut h }.l.deep());
    let mut a = [1u8, 2, 3];
    line(a.len());
    a.add(4);
    line(a[0] as u64);
    line(a.wrapping_add(1));
    line([1u8, 2].len() as u64);
    line((&a[1..]).len() as u64);
    line(a[1..].len() as u64);
    let p = &a[0] as *const u8;
    line(p.len() + p.is_null() as u64);
    line(250u8.wrapping_add(10) as u64);
    line("four".len() as u64);
    line(order(Ctr(3), 4));
    line(order(6u64, 7));
    let c = if h.l.is_null() { mk(1) } else { mk(2) }.len();
    line(c);
    let m = match h.l.n {
        0 => mk(1),
        _ => mk(3),
    }
    .deep();
    line(m);
}
