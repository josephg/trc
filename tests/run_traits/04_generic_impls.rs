// Impls for generic types, conditional impls, and traits as bounds of impls and structs' methods.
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

trait Size {
    fn size(&self) -> u64;
}
trait Make {
    fn make(n: u64) -> Self;
}
struct One(u8);
struct Pair<A, B> {
    a: A,
    b: B,
}
enum Maybe<T> {
    No,
    Yes(T),
}
impl Size for One {
    fn size(&self) -> u64 {
        self.0 as u64
    }
}
impl Make for One {
    fn make(n: u64) -> Self {
        One(n as u8)
    }
}
impl<A: Size, B: Size> Size for Pair<A, B> {
    fn size(&self) -> u64 {
        self.a.size() * 10 + self.b.size()
    }
}
impl<A, B> Make for Pair<A, B>
where
    A: Make,
    B: Make,
{
    fn make(n: u64) -> Self {
        Pair { a: A::make(n), b: B::make(n + 1) }
    }
}
impl<T: Size> Size for Maybe<T> {
    fn size(&self) -> u64 {
        match self {
            Maybe::No => 0,
            Maybe::Yes(t) => t.size() + 1,
        }
    }
}
impl<T: Make> Maybe<T> {
    fn fill(self, n: u64) -> T {
        match self {
            Maybe::No => T::make(n),
            Maybe::Yes(t) => t,
        }
    }
}
impl<T: Size> Pair<T, T> {
    fn cmp(&self) -> bool {
        self.a.size() < self.b.size()
    }
}
// Selected by arguments.
trait Kind {
    fn kind(&self) -> u64;
}
impl Kind for Maybe<One> {
    fn kind(&self) -> u64 {
        1
    }
}
impl Kind for One {
    fn kind(&self) -> u64 {
        7
    }
}
impl<T: Kind> Kind for Maybe<Maybe<T>> {
    fn kind(&self) -> u64 {
        match self {
            Maybe::No => 2,
            Maybe::Yes(Maybe::No) => 3,
            Maybe::Yes(Maybe::Yes(x)) => 100 + x.kind(),
        }
    }
}
fn total<T: Size + Make>(k: u64) -> u64 {
    let p: Pair<T, Pair<T, T>> = Make::make(k);
    p.size()
}

fn main() {
    let p = Pair { a: One(3), b: Pair { a: One(4), b: One(5) } };
    line(p.size());
    line(Maybe::Yes(p).size());
    line(total::<One>(1));
    line(total::<Pair<One, One>>(1));
    line(Maybe::<One>::No.fill(4).size() + One(0).size());
    let q: One = Maybe::No.fill(6);
    line(q.size());
    line(Pair { a: One(1), b: One(2) }.cmp() as u64);
    let m: Maybe<Maybe<Maybe<One>>> = Maybe::Yes(Maybe::Yes(Maybe::Yes(One(1))));
    line(m.kind());
    let m: Maybe<Maybe<One>> = Maybe::Yes(Maybe::No);
    line(m.kind());
    let m = Maybe::Yes(Maybe::<One>::No);
    line(m.size());
}
