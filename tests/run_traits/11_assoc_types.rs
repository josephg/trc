// Associated types: through layers of impls, with bounds and constraints, in fields, as open types, and as `<<`.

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

trait Show {
    fn show(&self) -> u64;
}
impl Show for u8 {
    fn show(&self) -> u64 {
        *self as u64
    }
}
impl Show for u64 {
    fn show(&self) -> u64 {
        *self + 1000
    }
}
impl Show for &str {
    fn show(&self) -> u64 {
        self.len() as u64 + 500
    }
}
impl<A: Show, B: Show> Show for (A, B) {
    fn show(&self) -> u64 {
        self.0.show() * 7 + self.1.show()
    }
}
enum Opt<T> {
    None,
    Some(T),
}
trait Iter {
    type Item: Show;
    type Rev: Iter<Item = Self::Item>;
    fn next(&mut self) -> Opt<Self::Item>;
    fn rev(self) -> Self::Rev;
    fn sum(&mut self) -> u64 {
        let mut s = 0;
        while let Opt::Some(x) = self.next() {
            s = s * 3 + x.show();
        }
        s
    }
    fn last_or(&mut self, d: Self::Item) -> Self::Item {
        let mut r = d;
        loop {
            match self.next() {
                Opt::Some(x) => r = x,
                Opt::None => return r,
            }
        }
    }
}
struct Up(u8, u8);
struct Down(u8, u8);
impl Iter for Up {
    type Item = u8;
    type Rev = Down;
    fn next(&mut self) -> Opt<u8> {
        if self.0 == self.1 {
            Opt::None
        } else {
            self.0 += 1;
            Opt::Some(self.0)
        }
    }
    fn rev(self) -> Down {
        Down(self.0, self.1)
    }
}
impl Iter for Down {
    type Item = u8;
    type Rev = Up;
    fn next(&mut self) -> Opt<Self::Item> {
        if self.0 == self.1 {
            return Opt::None;
        }
        self.1 -= 1;
        Opt::Some(self.1 + 1)
    }
    fn rev(self) -> Self::Rev {
        Up(self.0, self.1)
    }
}
struct Words(u64);
impl Iter for Words {
    type Item = &'static str;
    type Rev = Words;
    fn next(&mut self) -> Opt<&'static str> {
        self.0 += 1;
        match self.0 {
            1 => Opt::Some("a"),
            2 => Opt::Some("bcd"),
            _ => Opt::None,
        }
    }
    fn rev(self) -> Words {
        self
    }
}
struct Zip<A, B>(A, B);
impl<A: Iter, B: Iter> Iter for Zip<A, B> {
    type Item = (A::Item, B::Item);
    type Rev = Zip<A::Rev, B::Rev>;
    fn next(&mut self) -> Opt<(A::Item, B::Item)> {
        let a = match self.0.next() {
            Opt::Some(a) => a,
            Opt::None => return Opt::None,
        };
        match self.1.next() {
            Opt::Some(b) => Opt::Some((a, b)),
            Opt::None => Opt::None,
        }
    }
    fn rev(self) -> Zip<A::Rev, B::Rev> {
        Zip(self.0.rev(), self.1.rev())
    }
}
struct Held<I: Iter> {
    one: I::Item,
    many: [Opt<I::Item>; 2],
    it: I,
}
fn hold<I: Iter>(mut it: I, d: I::Item) -> Held<I> {
    let one = it.last_or(d);
    let many = [Opt::None, Opt::Some(one_of(&mut it, one))];
    if let Opt::Some(one) = it.next() {
        return Held { one, many, it };
    }
    Held { one: again(&many), many, it }
}
fn one_of<I: Iter>(_: &mut I, x: I::Item) -> I::Item {
    x
}
fn again<T>(l: &[Opt<T>; 2]) -> T {
    match &l[1] {
        Opt::Some(t) => unsafe { (t as *const T).read() },
        Opt::None => loop {},
    }
}
fn twice<I: Iter>(it: I) -> u64
where
    <<I as Iter>::Rev as Iter>::Rev: Iter<Item = I::Item>,
{
    let mut a = it.rev();
    let x = a.next();
    let mut b = a.rev().rev();
    let y: Opt<<I::Rev as Iter>::Item> = b.next();
    item(&x) * 100 + item(&y) + b.sum()
}
fn item<T: Show>(x: &Opt<T>) -> u64 {
    match x {
        Opt::Some(x) => x.show(),
        Opt::None => 9,
    }
}
fn bytes<I: Iter<Item = u8>>(mut i: I) -> u8 {
    match i.next() {
        Opt::Some(b) => b + 1,
        Opt::None => 0,
    }
}
trait Add<R> {
    type Out;
    fn plus(self, r: R) -> Self::Out;
}
impl Add<u8> for u64 {
    type Out = u64;
    fn plus(self, r: u8) -> u64 {
        self + r as u64
    }
}
impl Add<u64> for u8 {
    type Out = (u8, u64);
    fn plus(self, r: u64) -> (u8, u64) {
        (self, r)
    }
}
fn chain<A, B>(a: A, b: B) -> <A::Out as Add<u8>>::Out
where
    A: Add<B>,
    A::Out: Add<u8>,
{
    a.plus(b).plus(5)
}
impl Add<u8> for (u8, u64) {
    type Out = u64;
    fn plus(self, r: u8) -> u64 {
        self.0 as u64 * self.1 + r as u64
    }
}
fn main() {
    line(Up(0, 4).sum());
    line(Zip(Up(0, 4), Words(0)).sum());
    line(Up(2, 6).last_or(1) as u64);
    let h = hold(Zip(Up(0, 3), Down(5, 9)), (1, 2));
    line(h.one.show() + item(&h.many[1]) + item(&h.many[0]));
    let mut i = h.it;
    line(i.sum());
    let h = hold(Words(0), "xyz12");
    line(h.one.len() as u64 + item(&h.many[1]));
    line(twice(Up(0, 6)));
    line(twice(Zip(Down(0, 3), Words(0))));
    line(bytes(Up(8, 9)) as u64);
    line(chain(4u64, 2u8));
    line(chain(4u8, 20u64));
    let x: <<Zip<Up, Down> as Iter>::Rev as Iter>::Item = (4, 5);
    line(x.show());
}
