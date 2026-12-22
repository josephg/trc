// SPEC 11.5. Temporaries drop at the end of the statement, in reverse order of creation.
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

struct S {
    a: D,
    b: D,
}
impl D {
    fn val(&self) -> i64 {
        self.0
    }
    fn next(&self) -> D {
        D(self.0 + 1)
    }
    fn into(self) -> i64 {
        put(b'i');
        self.0
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn sum(a: &D, b: &D) -> i64 {
    put(b's');
    a.0 + b.0
}
fn both(n: i64) -> S {
    S { a: D(n), b: D(n + 1) }
}
fn mixed(a: D, b: &D, c: D) -> i64 {
    a.0 + b.0 + c.0
}
fn show(n: i64) {
    put(b'=');
    p(n);
}
fn main() {
    show(make(1).val() + make(2).val());
    nl();
    let x = sum(&make(3), &make(4));
    put(b';');
    show(x);
    nl();
    show(make(5).next().next().val());
    nl();
    show(mixed(make(10), &make(11), make(12)));
    nl();
    // A field of a temporary: the whole value drops at the end.
    let n = both(20).b.0;
    put(b';');
    show(n);
    // A field moved out of a temporary.
    let b = both(30).b;
    put(b';');
    show(b.0);
    nl();
    let t = (make(40).val(), make(41).0, make(42).into());
    put(b';');
    show(t.0 + t.1 + t.2);
    let a = [make(43).0, make(44).0];
    show(a[0] + a[1]);
    nl();
    let mut z = 0;
    z += make(50).0;
    put(b';');
    z = make(51).0 + z;
    put(b';');
    show(z);
    let mut arr = [1i64, 2, 3];
    arr[(make(1).0) as usize] = make(52).0;
    put(b';');
    show(arr[1]);
    nl();
    // An expression statement and an unused result.
    make(60).val();
    put(b';');
    make(61).next();
    put(b';');
    (make(62), make(63));
    put(b';');
    &make(64);
    put(b';');
    {
        make(65)
    };
    put(b';');
    make(66).0;
    nl();
    // Blocks inside an expression end their own statements.
    show(
        make(70).0 + {
            let k = make(71).0;
            put(b',');
            k + make(72).0
        },
    );
    nl();
}
