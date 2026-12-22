// SPEC 11.3. Associated types: in signatures, fields, bounds, bodies, aliases and nested; opaque under a bound.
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

trait Iter {
    type Item;
    fn next(&mut self) -> Opt<Self::Item>;
    fn count(&mut self) -> i64 {
        let mut n = 0;
        while let Opt::Some(_) = self.next() {
            n += 1;
        }
        n
    }
}
enum Opt<T> {
    None,
    Some(T),
}
trait Num {
    fn num(&self) -> i64;
}
impl Num for i64 {
    fn num(&self) -> i64 {
        *self
    }
}
impl Num for bool {
    fn num(&self) -> i64 {
        if *self { 1000 } else { 0 }
    }
}
impl<A: Num, B: Num> Num for (A, B) {
    fn num(&self) -> i64 {
        self.0.num() * 10 + self.1.num()
    }
}
struct Up {
    at: i64,
    end: i64,
}
impl Iter for Up {
    type Item = i64;
    fn next(&mut self) -> Opt<i64> {
        if self.at == self.end {
            return Opt::None;
        }
        self.at += 1;
        Opt::Some(self.at)
    }
}
struct Flip(bool, i64);
impl Iter for Flip {
    type Item = bool;
    fn next(&mut self) -> Opt<Self::Item> {
        self.1 -= 1;
        self.0 = !self.0;
        if self.1 < 0 { Opt::None } else { Opt::Some(self.0) }
    }
}
// In a field, with the bound on the struct.
struct Peek<I: Iter> {
    it: I,
    held: Opt<I::Item>,
}
impl<I: Iter> Peek<I> {
    fn new(mut it: I) -> Self {
        let held = it.next();
        Peek { it, held }
    }
    fn peek(&self) -> &Opt<I::Item> {
        &self.held
    }
}
impl<I: Iter> Iter for Peek<I> {
    type Item = <I as Iter>::Item;
    fn next(&mut self) -> Opt<I::Item> {
        let mut new = self.it.next();
        swap(&mut self.held, &mut new);
        new
    }
}
fn swap<T>(a: &mut T, b: &mut T) {
    unsafe {
        let (x, y) = ((a as *mut T).read(), (b as *mut T).read());
        (a as *mut T).write(y);
        (b as *mut T).write(x);
    }
}
struct Zip<A, B>(A, B);
impl<A: Iter, B: Iter> Iter for Zip<A, B> {
    type Item = (A::Item, B::Item);
    fn next(&mut self) -> Opt<Self::Item> {
        match (self.0.next(), self.1.next()) {
            (Opt::Some(a), Opt::Some(b)) => Opt::Some((a, b)),
            _ => Opt::None,
        }
    }
}
// A bound on a projection, and a projection as parameter, local and result.
fn last<I>(it: &mut I, first: I::Item) -> I::Item
where
    I: Iter,
    I::Item: Num,
{
    let mut held: I::Item = first;
    let mut sum = 0;
    while let Opt::Some(x) = it.next() {
        sum += x.num();
        held = x;
    }
    p(sum);
    held
}
// A projection of a projection.
trait Make {
    type It: Iter;
    fn iter(&self) -> Self::It;
}
struct Range(i64);
impl Make for Range {
    type It = Peek<Up>;
    fn iter(&self) -> Self::It {
        Peek::new(Up { at: 0, end: self.0 })
    }
}
fn first<M: Make>(m: &M, or: <M::It as Iter>::Item) -> <<M as Make>::It as Iter>::Item {
    let mut it = m.iter();
    match it.next() {
        Opt::Some(x) => x,
        Opt::None => or,
    }
}
type Pair = <Zip<Up, Flip> as Iter>::Item;
fn swap_pair(x: Pair) -> (bool, i64) {
    (x.1, x.0)
}
fn main() {
    p(Up { at: 0, end: 5 }.count());
    let mut z = Zip(Peek::new(Up { at: 0, end: 9 }), Flip(false, 3));
    let l = last(&mut z, (0, false));
    p(l.0);
    p(l.1 as i64);
    nl();
    let k = Peek::new(Up { at: 6, end: 9 });
    if let Opt::Some(n) = k.peek() {
        p(*n);
    }
    // The type is known here, so arithmetic works.
    p(first(&Range(3), 40) + 1);
    p(first(&Range(0), 40) + 1);
    let x: <Up as Iter>::Item = 5;
    p(x);
    p(swap_pair((77, true)).1);
    nl();
}
