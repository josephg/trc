// SPEC 11.3. Methods, consts and types of supertraits through a bound, also indirect and diamond-shaped.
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

trait Base {
    type Id;
    const K: i64;
    fn id(&self) -> Self::Id;
    fn base(&self) -> i64;
    fn make() -> Self;
}
trait Left: Base {
    fn left(&self) -> i64 {
        self.base() * 2
    }
}
trait Right: Base {
    fn right(&self) -> i64 {
        self.base() + Self::K
    }
}
trait Both: Left + Right {
    fn both(&self) -> i64 {
        self.left() * 1000 + self.right() + self.base()
    }
}
// A supertrait with an argument.
trait To<T> {
    fn to(&self) -> T;
}
trait Num: To<i64> + To<bool> {
    fn num(&self) -> i64 {
        let n: i64 = self.to();
        let b: bool = self.to();
        if b { n } else { -n }
    }
}
struct S(i64);
impl Both for S {}
impl Right for S {}
impl Left for S {
    fn left(&self) -> i64 {
        7
    }
}
impl Base for S {
    type Id = u8;
    const K: i64 = 50;
    fn id(&self) -> u8 {
        self.0 as u8
    }
    fn base(&self) -> i64 {
        self.0
    }
    fn make() -> S {
        S(4)
    }
}
impl To<i64> for S {
    fn to(&self) -> i64 {
        self.0
    }
}
impl To<bool> for S {
    fn to(&self) -> bool {
        self.0 > 3
    }
}
impl Num for S {}
fn take<T: Both>(t: &T) -> T::Id {
    p(t.both());
    p(t.base());
    p(T::K);
    p(T::make().right());
    p(<T as Left>::left(t));
    needs_left(t);
    t.id()
}
fn needs_left<T: Left>(t: &T) {
    p(t.left() + t.base());
}
fn num<T: Num>(t: T) -> i64 {
    t.num()
}
// The bound of a supertrait's associated type.
trait Holder {
    type In: Base;
    fn inner(&self) -> Self::In;
}
struct H;
impl Holder for H {
    type In = S;
    fn inner(&self) -> S {
        S(6)
    }
}
fn deep<X: Holder>(x: &X) -> i64 {
    x.inner().base() + <X::In as Base>::K
}
fn main() {
    p(take(&S(9)) as i64);
    nl();
    p(num(S(5)));
    p(num(S(2)));
    p(deep(&H));
    nl();
}
