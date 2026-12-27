// What core is told to clone as a copy: tuples, fns, closures and types that derive both. And a `clone` by hand is called, also within these.
#![feature(trivial_clone)]
use std::cell::Cell;
use std::clone::TrivialClone;
fn n<T: TrivialClone>(t: T) -> usize { std::mem::size_of_val(&t) }
fn pair<A: TrivialClone, B: TrivialClone>(a: A, b: B) -> usize { n((a, b)) }
fn own(x: u8) -> u8 { x }
#[derive(Clone, Copy, Debug, PartialEq)] struct Point { x: u16, y: u16 }
#[derive(Clone, Copy, Debug, PartialEq)] enum Kind { No, Some(Point), Two(u8, u64) }
thread_local! { static CLONES: Cell<u32> = Cell::new(0); }
#[derive(Copy, Debug)] struct Counted(u32);
impl Clone for Counted { fn clone(&self) -> Self { CLONES.set(CLONES.get() + 1); Counted(self.0 + 100) } }
#[derive(Clone, Copy, Debug)] struct Holds(Counted);
#[derive(Clone, Copy, Debug)] struct Generic<T>(T);
#[derive(Clone, Copy, Debug)] struct Fixed<'a, const N: usize>([u16; N], &'a str);
#[derive(Clone, Copy, Debug)] struct Within<const N: usize>(Counted, [u8; N]);
fn count<T: Clone>(l: Vec<T>) -> (u32, Vec<T>) { CLONES.set(0); let l = l.clone(); (CLONES.get(), l) }
fn main() {
    let v = 7u8;
    println!("{} {} {} {}", n((1u8, 2u16)), n(()), n([(1u8, 2u16); 3]), n(((1u8, 'a'), [2u16; 2])));
    println!("{} {} {} {}", n(own), n(own as fn(u8) -> u8), n(move || v), n(|| 1));
    println!("{} {} {}", n(Point { x: 1, y: 2 }), n((Kind::No, 1u8)), pair(1u8, Point { x: 1, y: 2 }));
    println!("{:?}", count(vec![(1u8, 'x'), (2, 'y')]));
    println!("{:?}", count(vec![Point { x: 1, y: 2 }; 3]));
    println!("{:?}", count(vec![Kind::Two(1, 2), Kind::Some(Point { x: 3, y: 4 }), Kind::No]));
    println!("{:?}", count(vec![Counted(1), Counted(2)]));
    println!("{:?}", count(vec![(Counted(1), 5u8), (Counted(2), 6)]));
    println!("{:?}", count(vec![Generic(Counted(1))]));
    println!("{} {:?}", n(Fixed([1, 2, 3], "x")), count(vec![Fixed([1, 2], "x"); 2]));
    println!("{:?}", count(vec![Within(Counted(1), [7; 3])]));
    println!("{:?}", count(vec![Holds(Counted(1)), Holds(Counted(2))]));
    println!("{:?}", count(vec![String::from("a"), String::from("b")]));
    println!("{:?}", count(vec![(1, String::from("a"))]));
    println!("{:?}", [(Counted(3), 1u8)].clone());
}
