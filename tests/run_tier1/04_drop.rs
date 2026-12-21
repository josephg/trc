// Tier 1: Drop order, moves, drop flags, temporaries, loops, generic owners.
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

struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        p(self.0);
    }
}

struct Boxed<T> {
    ptr: *mut T,
}
impl<T> Boxed<T> {
    fn new(v: T) -> Boxed<T> {
        unsafe {
            let ptr = malloc(core::mem::size_of::<T>()) as *mut T;
            ptr.write(v);
            Boxed { ptr }
        }
    }
}
impl<T> Drop for Boxed<T> {
    fn drop(&mut self) {
        unsafe {
            self.ptr.read(); // moved out into a temporary, dropped here
            free(self.ptr as *mut u8);
        }
        put(b'f');
    }
}

enum Maybe<T> {
    Nothing,
    Just(T),
}
struct Outer {
    z: D,
    a: D,
    n: i64,
}
impl Drop for Outer {
    fn drop(&mut self) {
        p(self.n);
    }
}

fn consume<T>(_x: T) {}
fn make(n: i64) -> D {
    put(b'm');
    D(n)
}
impl D {
    fn val(&self) -> i64 {
        self.0
    }
}

fn params(_a: D, _b: D) -> i64 {
    let _l1 = D(3);
    let _l2 = D(4);
    put(b'r');
    _l1.0
}

fn conditional(c: bool) {
    let x = D(20);
    let y = D(21);
    if c {
        consume(x); // needs a drop flag
    }
    put(b'e');
    consume(y);
}

fn early(n: i64) -> i64 {
    let _g = D(30);
    for i in 0..5 {
        let _h = D(40 + i);
        if i == 1 {
            continue;
        }
        if i == n {
            return i;
        }
    }
    0
}

fn main() {
    p(params(D(1), D(2)));
    nl();
    conditional(true);
    conditional(false);
    nl();
    p(early(2));
    nl();
    // Fields drop after the containing Drop impl, in declaration order.
    {
        let _o = Outer { a: D(1), z: D(2), n: 3 };
    }
    // Assignment drops the old value after evaluating the new one.
    let mut v = D(50);
    v = make(51);
    put(b'=');
    let w = v; // move: only `w` is dropped
    v = D(52);
    nl();
    // Temporaries drop at the end of the statement; `_` does not bind.
    p(make(60).val() + make(61).val());
    let _ = D(62);
    let _k = D(63);
    make(64);
    nl();
    // Moves out by pattern, partial moves from a tuple.
    let m = Maybe::Just(D(70));
    match m {
        Maybe::Just(d) => {
            put(b'g');
            p(d.val());
        }
        Maybe::Nothing => {}
    }
    let pair = (D(71), D(72));
    consume(pair.1);
    put(b'|');
    let arr = [D(73), D(74)];
    consume(arr);
    nl();
    let b = Boxed::new(Boxed::new(D(80)));
    consume(b);
    let _empty: Maybe<D> = Maybe::Nothing;
    let u: D;
    if w.0 == 51 {
        u = D(81); // conditionally initialised
        consume(u);
    }
    nl();
}
