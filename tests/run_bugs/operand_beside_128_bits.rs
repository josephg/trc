// The left operand of an operator, whose type is known only later: that the right one has 128 bits says nothing of it.
use std::ops::*;
#[derive(Clone, Copy, Debug, PartialEq)]
struct A(u128);
impl Mul<u128> for A {
    type Output = u8;
    fn mul(self, n: u128) -> u8 {
        (self.0 * n) as u8
    }
}
impl SubAssign<i128> for A {
    fn sub_assign(&mut self, n: i128) {
        self.0 -= n as u128;
    }
}
impl Add<u128> for A {
    type Output = u128;
    fn add(self, n: u128) -> u128 {
        self.0 + n
    }
}
impl PartialEq<u128> for A {
    fn eq(&self, n: &u128) -> bool {
        self.0 == *n
    }
}
impl PartialOrd<u128> for A {
    fn partial_cmp(&self, n: &u128) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(n)
    }
}
fn told<T>(_: &Option<T>, _: T) {}
fn main() {
    let big = 5u128 << 70 | 3;
    let mut o = None;
    if big > 4 {
        o = Some(Default::default());
    }
    let x = o.unwrap_or_default();
    let y = x + big;
    let z: u128 = x;
    println!("{y} {z}");

    let mut v = Vec::new();
    for i in 0..3u8 {
        v.push(i.into());
    }
    let r = v.iter().map(|x: &u128| *x * big).sum::<u128>();
    println!("{r}");

    let mut p = None;
    told(&p, A(7));
    p = Some(A(9));
    let q = p.unwrap();
    println!("{} {} {}", q * 3u128, q == 9u128, q > big);

    let sum = |x: &Option<A>| {
        let mut l = vec![];
        l.extend(*x);
        let s: u128 = l.pop().map(|a| a + 1u128).unwrap();
        s
    };
    println!("{}", sum(&p));

    let f = |x, y: u128| -> u8 { Mul::mul(x, y) };
    println!("{}", f(A(5), 4));
    let (mut c, less) = ("40".parse().unwrap(), 9i128);
    c -= less;
    println!("{}", c * -1i128);
    let _: i128 = c;
}
