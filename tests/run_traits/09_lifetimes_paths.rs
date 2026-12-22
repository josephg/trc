// Lifetimes in trait positions, bounds given as paths, traits on enums, `Self` in patterns, qualified calls.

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

mod t {
    pub trait View<'a>: Sized {
        fn view(&'a self) -> &'a [u8];
        fn first<'b>(&'a self, _o: &'b u8) -> u64
        where
            'a: 'b,
        {
            self.view()[0] as u64
        }
        fn new(b: &'a [u8]) -> Self;
    }
    pub trait Node {
        fn depth(&self) -> u64;
        fn leaf() -> Self
        where
            Self: Sized;
        fn is_leaf(&self) -> bool {
            self.depth() == 0
        }
    }
}
struct Buf<'a> {
    b: &'a [u8],
}
impl<'a, 'x> t::View<'a> for Buf<'x>
where
    'a: 'x,
{
    fn view(&'a self) -> &'a [u8] {
        self.b
    }
    fn new(b: &'a [u8]) -> Self {
        Buf { b }
    }
}
fn look<'a, T: t::View<'a> + 'a>(v: &'a T) -> u64 {
    <T as t::View>::first(v, &1) + v.view().len() as u64
}

enum Tree<'a, T> {
    Leaf,
    Branch(&'a Tree<'a, T>, T, &'a Tree<'a, T>),
}
impl<'a, T: Copy + Weight> t::Node for Tree<'a, T> {
    fn depth(&self) -> u64 {
        match self {
            Self::Leaf => 0,
            Self::Branch(l, w, r) => {
                let (a, b) = (l.depth(), r.depth());
                1 + if a > b { a } else { b } + w.weight()
            }
        }
    }
    fn leaf() -> Self {
        Self::Leaf
    }
}
trait Weight {
    fn weight(self) -> u64;
}
impl Weight for u8 {
    fn weight(self) -> u64 {
        self as u64
    }
}
impl Weight for (u8, bool) {
    fn weight(self) -> u64 {
        if self.1 { self.0 as u64 } else { 0 }
    }
}
fn both<A, B>(a: &A, b: &B) -> bool
where
    A: self::t::Node,
    B: crate::t::Node,
{
    a.is_leaf() && b.is_leaf() || <A as t::Node>::leaf().is_leaf() && B::leaf().depth() > 0
}
mod user {
    use super::t::*;
    pub fn d<T: Node + super::Extra>(x: T) -> u64 {
        x.depth() * T::extra(&x) + <T>::extra(&x)
    }
}
pub trait Extra {
    fn extra(&self) -> u64;
}
impl<T: t::Node> Extra for T {
    fn extra(&self) -> u64 {
        self.depth() + 3
    }
}

fn main() {
    let d = [5u8, 6, 7];
    let b: Buf = t::View::new(&d);
    line(look(&b));
    let l = Tree::Leaf;
    let n = Tree::Branch(&l, 2u8, &l);
    let m = Tree::Branch(&n, 1, &l);
    line(user::d(m));
    let l = <Tree<(u8, bool)> as t::Node>::leaf();
    let n = Tree::Branch(&l, (4, true), &l);
    let m = Tree::Branch(&n, (9, false), &n);
    line(user::d(m));
    line(both(&l, &n) as u64);
    line(both(&l, &Tree::<u8>::Leaf) as u64);
    line(n.extra());
}
