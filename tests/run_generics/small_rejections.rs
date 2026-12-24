// Valid programs that were refused: a list of small things.
use std::cell::{Cell, UnsafeCell};
use std::mem::{ManuallyDrop, MaybeUninit};

trait Lend {
    type Item<'a>
    where
        Self: 'a;
    fn lend<'a>(&'a mut self) -> Self::Item<'a>;
}
struct Window(Vec<i32>, usize);
impl Lend for Window {
    type Item<'a> = &'a [i32];
    fn lend<'a>(&'a mut self) -> &'a [i32] {
        self.1 += 1;
        &self.0[self.1 - 1..]
    }
}
// `>=` is a `>` and a `=`.
#[rustfmt::skip]
fn total<T: for<'a> Lend<Item<'a>=&'a [i32]>>(mut t: T) -> i32 {
    t.lend().iter().sum::<i32>() + t.lend().iter().sum::<i32>()
}

trait Maker {
    type Out<G>: Make<G>;
}
trait Make<G> {
    fn make(g: G) -> G {
        g
    }
}
struct Same;
impl<G> Make<G> for Same {}
impl Maker for u8 {
    type Out<G> = Same;
}
// The arguments of `Out` are found out.
fn made<T: Maker>() -> (i32, String) {
    (T::Out::make(3), T::Out::make("x".to_string()))
}

struct Nothing;
#[allow(dead_code)]
#[repr(transparent)]
struct Thin {
    value: i32,
    a: ManuallyDrop<Nothing>,
    b: MaybeUninit<Nothing>,
    c: Cell<Nothing>,
    d: UnsafeCell<Nothing>,
}

// A struct and a variable of the same name.
#[allow(non_camel_case_types)]
fn names() -> u32 {
    struct point {
        x: u32,
    }
    let point = 2;
    let x = point + 1;
    let point: point = point { x };
    if point.x == 3 { point.x * 2 } else { 0 }
}

fn double<T>(t: T) -> T {
    t
}

fn main() {
    println!("{}", total(Window(vec![1, 2, 3], 0)));
    println!("{:?}", made::<u8>());
    println!("{}", std::mem::size_of::<Thin>());
    println!("{}", names());
    // The place of a fn is one that may be written to, if it is a variable.
    let mut f = double::<u8>;
    println!("{}", f(1));
    f = double::<u8>;
    println!("{}", f(2));
}
