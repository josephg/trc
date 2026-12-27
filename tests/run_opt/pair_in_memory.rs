// flags: -O
// A slice in memory is two locals beside each other. The second one, its length, is written as itself, but others read it
// behind the address of the first: such a write is not one that nobody reads.
#[derive(Clone, Copy)]
struct Number(usize);
trait Tell {
    fn tell(&self) -> usize;
}
impl Tell for u8 {
    fn tell(&self) -> usize {
        *self as usize
    }
}
impl Tell for Number {
    fn tell(&self) -> usize {
        self.0
    }
}

#[inline(never)]
fn seen<T>(x: &T) {
    std::hint::black_box(x);
}
#[inline(never)]
fn length(x: &&[u8]) -> usize {
    x.len()
}
#[inline(never)]
fn shorten(x: &mut &[u8]) {
    *x = &x[1..];
}
#[inline(never)]
fn told(x: &&dyn Tell) -> usize {
    x.tell()
}

// Only in a fn where a small copy has become a store are such writes looked for: hence `a` and `b`.
#[inline(never)]
fn slice(mut v: &[u8], x: usize) -> usize {
    let a = Number(x);
    let b = a;
    seen(&a);
    seen(&b);
    if x > 1 {
        v = b"other";
    }
    shorten(&mut v);
    length(&v) * 100 + v.len() * 10 + b.0
}
#[inline(never)]
fn text(mut v: &str, x: usize) -> usize {
    let a = Number(x);
    let b = a;
    seen(&a);
    seen(&b);
    if x > 1 {
        v = "longer than that";
    }
    seen(&v);
    v.len() * 10 + b.0
}
#[inline(never)]
fn object(mut v: &dyn Tell, x: usize) -> usize {
    let a = Number(x);
    let b = a;
    seen(&a);
    seen(&b);
    if x > 1 {
        v = &Number(5);
    }
    told(&v) * 10 + b.0
}

fn main() {
    println!("{} {}", slice(b"one two", 1), slice(b"abc", 2));
    println!("{} {}", text("one two", 1), text("abc", 2));
    println!("{} {}", object(&7u8, 1), object(&8u8, 2));
}
