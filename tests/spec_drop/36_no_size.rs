// SPEC 11.5. Types without size have a Drop too, and it is counted.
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

static mut COUNT: i64 = 0;
struct Z;
impl Drop for Z {
    fn drop(&mut self) {
        unsafe {
            COUNT += 1;
        }
        put(b'z');
    }
}
struct Guard(Z, Z);
struct Mark<T> {
    _t: [T; 0],
    z: Z,
}
enum E {
    A(Z),
    B,
}
fn count() -> i64 {
    unsafe { COUNT }
}
fn eat(_z: Z) {
    put(b'e');
}
fn make() -> Z {
    put(b'm');
    Z
}
impl Z {
    fn touch(&self) -> i64 {
        1
    }
}
fn cond(c: bool) {
    let z = Z;
    if c {
        eat(z);
    }
    put(b'.');
}
fn main() {
    {
        let _a = Z;
        let _b = Guard(Z, make());
        put(b'.');
    }
    p(count());
    nl();
    {
        let a = [make(), Z, Z];
        p(a.len() as i64);
        let _m: Mark<D> = Mark { _t: [], z: Z };
    }
    p(count());
    nl();
    cond(true);
    cond(false);
    Z;
    make().touch();
    let _ = Z;
    put(b'.');
    p(count());
    nl();
    let mut e = E::A(Z);
    e = E::B;
    put(b'.');
    e = E::A(make());
    let z = make();
    let f = move || z.touch();
    p(f());
    let g = || eat(make());
    g();
    if let E::A(z) = e {
        eat(z);
    }
    p(count());
    nl();
}
