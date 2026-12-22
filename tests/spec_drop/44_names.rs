// SPEC 11.5 and 4. `drop` is an ordinary name: only the method of the trait Drop cannot be called.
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

fn drop<T>(_x: T) {
    put(b'd');
}
struct A {
    d: D,
}
impl A {
    fn drop(self, n: i64) -> i64 {
        put(b'A');
        self.d.0 + n
    }
}
// Has both: the inherent method is found first.
struct B {
    n: i64,
}
impl Drop for B {
    fn drop(&mut self) {
        put(b'B');
        p(self.n);
    }
}
impl B {
    fn drop(&self) -> i64 {
        put(b'i');
        self.n
    }
}
mod own {
    pub trait Drop {
        fn drop(&mut self) -> i64;
    }
    impl Drop for i64 {
        fn drop(&mut self) -> i64 {
            *self += 1;
            *self
        }
    }
    pub struct C(pub super::D);
    // Not the builtin trait: runs only when it is called.
    impl Drop for C {
        fn drop(&mut self) -> i64 {
            self.0 .0 + 100
        }
    }
    pub fn call(c: &mut C) -> i64 {
        let mut n = 5i64;
        c.drop() + n.drop()
    }
}
fn main() {
    let a = A { d: D(1) };
    p(a.drop(10));
    let b = B { n: 2 };
    p(b.drop());
    drop(b);
    put(b'.');
    drop((D(3), D(4)));
    nl();
    let mut c = own::C(D(5));
    p(own::call(&mut c));
    drop(c);
    drop(1u8);
    let drop = D(6);
    p(drop.0);
    nl();
}
