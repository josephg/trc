// Provided methods, overriding them, supertraits, and generic methods in traits.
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

trait Named {
    fn id(&self) -> u64;
    fn twice(&self) -> u64 {
        self.id() * 2
    }
}
trait Animal: Named {
    fn legs(&self) -> u64 {
        4
    }
    fn code(&self) -> u64 {
        self.twice() * 100 + self.legs()
    }
    fn with<T: Named>(&self, t: T) -> u64 {
        self.code() + t.twice()
    }
    fn swap<T>(self, t: T) -> (T, Self)
    where
        Self: Sized2 + Sized,
    {
        (t, self)
    }
}
trait Sized2 {}
trait Pet: Animal + Sized2 {
    fn full(self, n: u64) -> u64;
}
struct Dog(u64);
struct Bird {
    id: u8,
}
impl Sized2 for Dog {}
impl Sized2 for Bird {}
impl Named for Dog {
    fn id(&self) -> u64 {
        self.0
    }
}
impl Named for Bird {
    fn id(&self) -> u64 {
        self.id as u64
    }
    fn twice(&self) -> u64 {
        7
    }
}
impl Animal for Dog {}
impl Animal for Bird {
    fn legs(&self) -> u64 {
        2
    }
}
impl Pet for Dog {
    fn full(self, n: u64) -> u64 {
        self.code() + n
    }
}
impl Pet for Bird {
    fn full(self, n: u64) -> u64 {
        self.legs() + n
    }
}
fn all<P: Pet, Q>(p: P, q: Q) -> u64
where
    Q: Animal,
{
    // `twice` and `id` come from a supertrait of a supertrait.
    let a = p.twice() + p.id() * 10 + q.id();
    let b = q.with(Dog(3));
    a * 1_000_000 + b * 1000 + p.full(5)
}
fn only_super<P: Pet>(p: &P) -> u64 {
    named(p)
}
fn named<N: Named>(n: &N) -> u64 {
    n.twice()
}

fn main() {
    line(Dog(4).code());
    line(Bird { id: 5 }.code());
    line(all(Dog(4), Bird { id: 5 }));
    line(all(Bird { id: 6 }, Dog(2)));
    line(only_super(&Dog(21)));
    line(Dog(1).with(Bird { id: 1 }));
    line(Animal::with::<Dog>(&Dog(1), Dog(2)));
    let (x, d) = Dog(8).swap(3u16);
    line(x as u64 + d.0);
}
