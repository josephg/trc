// SPEC 11.3. Impls for primitives, references, pointers, tuples, arrays and unit; calls on literals.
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

trait Tag {
    fn tag(&self) -> i64;
    fn new() -> Self;
}
impl Tag for u8 {
    fn tag(&self) -> i64 {
        *self as i64
    }
    fn new() -> u8 {
        8
    }
}
impl Tag for i64 {
    fn tag(&self) -> i64 {
        *self + 1
    }
    fn new() -> i64 {
        64
    }
}
impl Tag for char {
    fn tag(&self) -> i64 {
        *self as u32 as i64
    }
    fn new() -> char {
        'n'
    }
}
impl Tag for () {
    fn tag(&self) -> i64 {
        -1
    }
    fn new() {}
}
impl<A: Tag, B: Tag> Tag for (A, B) {
    fn tag(&self) -> i64 {
        self.0.tag() * 1000 + self.1.tag()
    }
    fn new() -> (A, B) {
        (A::new(), B::new())
    }
}
impl<A: Tag> Tag for (A,) {
    fn tag(&self) -> i64 {
        self.0.tag() * -1
    }
    fn new() -> (A,) {
        (Tag::new(),)
    }
}
impl<T: Tag> Tag for [T; 2] {
    fn tag(&self) -> i64 {
        self[0].tag() + self[1].tag()
    }
    fn new() -> Self {
        [T::new(), T::new()]
    }
}
impl Tag for [u8; 3] {
    fn tag(&self) -> i64 {
        self.len() as i64
    }
    fn new() -> Self {
        [1, 2, 3]
    }
}
impl Tag for &'static str {
    fn tag(&self) -> i64 {
        self.len() as i64
    }
    fn new() -> &'static str {
        "static"
    }
}
impl<T> Tag for *const T {
    fn tag(&self) -> i64 {
        self.is_null() as i64
    }
    fn new() -> *const T {
        0 as *const T
    }
}
trait Up {
    fn up(&mut self);
}
impl Up for i64 {
    fn up(&mut self) {
        *self += 1;
    }
}
impl<'a, T: Up> Up for &'a mut T {
    fn up(&mut self) {
        (**self).up();
        (**self).up();
    }
}
impl<'a> Tag for &'a [i64] {
    fn tag(&self) -> i64 {
        self[0]
    }
    fn new() -> Self {
        &[42]
    }
}
fn show<T: Tag>(t: T) {
    p(t.tag());
}
fn fresh<T: Tag>() {
    p(T::new().tag());
}
fn main() {
    p(5u8.tag());
    p(5i64.tag());
    p('a'.tag());
    p(().tag());
    p((1u8, 'b').tag());
    p([1u8, 2].tag());
    p([1u8, 2, 3].tag());
    p("four".tag());
    nl();
    fresh::<u8>();
    fresh::<()>();
    fresh::<((u8, i64), (char,))>();
    fresh::<[(u8, u8); 2]>();
    fresh::<[u8; 3]>();
    fresh::<&'static str>();
    fresh::<*const u8>();
    nl();
    let a = [9i64, 8];
    show(&a[1..]);
    let mut n = 1i64;
    n.up();
    p(n);
    let mut r = &mut n;
    r.up();
    (&mut r).up();
    let mut rr = &mut r;
    Up::up(&mut rr);
    p(n);
    nl();
}
