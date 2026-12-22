// SPEC 11.3. `Self` in every position of a trait and an impl.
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

// `Clone` as a supertrait makes `Self` sized, which rustc wants for `(Self, i64)`, `Box1<Self>` and `Same<Self>`.
trait Tr: Clone {
    type Out;
    const ONE: Self;
    const PAIR: (Self, i64);
    fn make() -> Self;
    fn same(self) -> Self;
    fn pick<'a>(&'a self, other: &'a Self, first: bool) -> &'a Self;
    fn swap(&mut self, other: &mut Self);
    fn wrap(self) -> Box1<Self>;
    fn out(&self) -> Self::Out;
    fn opt(self, yes: bool) -> Maybe<Self>;
    fn count(all: &[Self]) -> usize;
    fn val(&self) -> i64;
    fn with(&self) -> i64 {
        // `Self` in a path and in a type.
        let r: &Self = self;
        Self::val(r) + <Self as Tr>::val(self)
    }
}
struct Box1<T>(T);
enum Maybe<T> {
    No,
    Yes(T),
}
#[derive(Clone, Copy)]
struct P<T> {
    a: T,
    b: i64,
}
impl Tr for P<u8> {
    type Out = (Self, Self);
    const ONE: Self = Self { a: 1, b: 1 };
    const PAIR: (Self, i64) = (P { a: 2, b: 3 }, 4);
    fn make() -> Self {
        Self { a: 5, b: 6 }
    }
    fn same(self) -> Self {
        let Self { a, b } = self;
        Self { a: a + 1, b, ..self }
    }
    fn pick<'a>(&'a self, other: &'a Self, first: bool) -> &'a Self {
        if first { self } else { other }
    }
    fn swap(&mut self, other: &mut Self) {
        let t: Self = *self;
        *self = *other;
        *other = t;
    }
    fn wrap(self) -> Box1<Self> {
        Box1::<Self>(self)
    }
    fn out(&self) -> Self::Out {
        (*self, Self::ONE)
    }
    fn opt(self, yes: bool) -> Maybe<Self> {
        if yes { Maybe::<Self>::Yes(self) } else { Maybe::No }
    }
    fn count(all: &[Self]) -> usize {
        all.len()
    }
    fn val(&self) -> i64 {
        self.a as i64 * 100 + self.b
    }
}
#[derive(Clone, Copy)]
enum E {
    X,
    Y(i64),
}
trait Flip {
    fn flip(self) -> Self;
    fn num(&self) -> i64;
}
impl Flip for E {
    fn flip(self) -> Self {
        match self {
            Self::X => Self::Y(8),
            Self::Y(_) => Self::X,
        }
    }
    fn num(&self) -> i64 {
        if let Self::Y(n) = self { *n } else { -1 }
    }
}
// `Self` as the argument of a trait, and in a bound.
trait Same<T> {
    fn same_as(&self, t: &T) -> bool;
}
impl Same<Self> for E {
    fn same_as(&self, t: &Self) -> bool {
        self.num() == t.num()
    }
}
trait Close: Same<Self> + Flip + Clone {
    fn close(&self, other: &Self) -> bool {
        self.same_as(other)
    }
}
impl Close for E {}
fn show<T: Tr>(t: T) -> i64 {
    let mut a = T::make();
    let mut b = t.same();
    a.swap(&mut b);
    p(a.pick(&b, true).val());
    p(a.pick(&b, false).val());
    p(T::ONE.val());
    p(T::PAIR.0.val() + T::PAIR.1);
    p(b.with());
    p(a.wrap().0.val());
    let n = T::count(&[T::make(), T::make()]);
    match b.opt(n == 2) {
        Maybe::Yes(x) => x.val(),
        Maybe::No => 0,
    }
}
fn main() {
    p(show(P { a: 9u8, b: 10 }));
    let (x, y) = P { a: 3u8, b: 4 }.out();
    p(x.val() + y.val());
    nl();
    p(E::X.flip().num());
    p(E::Y(4).flip().num());
    p(E::X.close(&E::Y(1).flip()) as i64);
    p(E::X.close(&E::Y(1)) as i64);
    nl();
}
