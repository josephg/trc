// SPEC 11.3 and 11.5. `read` copies without moving, `write` does not drop the old value; `*p = v` does.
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
struct S {
    a: D,
    b: (D, D),
}
fn slot() -> *mut D {
    unsafe { malloc(core::mem::size_of::<D>() * 4) as *mut D }
}
fn replace<T>(at: &mut T, v: T) -> T {
    unsafe {
        let q: *mut T = at;
        let old = q.read();
        q.write(v);
        old
    }
}
// Never dropped, since nothing owns the block.
fn forget<T>(v: T) {
    unsafe {
        (malloc(core::mem::size_of::<T>() + 1) as *mut T).write(v);
    }
}
fn main() {
    let q = slot();
    unsafe {
        q.write(D(1));
        *q = D(2);
        put(b'.');
        q.add(1).write(D(3));
        q.add(1).write(D(4));
        put(b'.');
        let d = q.read();
        p(d.0);
        q.write(D(5));
        put(b'.');
        p((*q).0);
        (*q.add(1)).0 = 6;
        q.add(1).read();
        put(b'.');
        let _ = q.read();
        free(q as *mut u8);
    }
    nl();
    let mut s = S { a: D(10), b: (D(11), D(12)) };
    let old = replace(&mut s.a, D(13));
    put(b'.');
    replace(&mut s.b, (D(14), D(15)));
    put(b'.');
    p(old.0);
    let old = replace(&mut s.b.1, old);
    p(old.0);
    forget(D(20));
    forget((D(21), 1u8));
    put(b'.');
    nl();
}
