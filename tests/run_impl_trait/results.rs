// `impl Trait` in results: of fns, methods, fns of traits and their defaults, within other types, by recursion, and
// auto traits that show through.
use std::fmt::{Debug, Display};

struct Loud(&'static str);
impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0)
    }
}

fn number() -> impl Display + Copy {
    7u8
}
fn evens(to: u32) -> impl Iterator<Item = u32> {
    (0..to).filter(|n| n % 2 == 0)
}
fn both() -> (impl Display, Option<impl Debug>) {
    ("a", Some(vec![1, 2]))
}
fn nested(words: Vec<&str>) -> impl Iterator<Item = impl Display + '_> {
    words.into_iter().map(|w| w.len())
}
fn adder(by: i32) -> impl Fn(i32) -> i32 {
    move |x| x + by
}
fn holds(name: &'static str) -> impl Debug + use<> {
    #[derive(Debug)]
    #[allow(dead_code)]
    struct Holds(u8, String);
    let _loud = Loud(name);
    Holds(3, name.to_string())
}
fn keeps(name: &'static str) -> impl FnOnce() -> usize {
    let loud = Loud(name);
    move || {
        let loud = loud;
        loud.0.len()
    }
}
fn generic<T: Clone + Debug>(x: T) -> impl Debug {
    (x.clone(), [x.clone(), x])
}
fn again(n: u32) -> impl Display {
    if n > 0 {
        let less = again(n - 1);
        println!("again {less}");
        return less;
    }
    1.5f64
}
fn counted<'a>(l: &'a [i32]) -> Box<dyn Iterator<Item = i32> + 'a> {
    Box::new(l.iter().copied())
}

trait Shapes {
    fn sides(&self) -> impl Iterator<Item = u32>;
    fn name(&self) -> impl Display {
        "nameless"
    }
    fn twice(&self) -> impl Iterator<Item = u32> {
        self.sides().map(|s| s * 2)
    }
}
struct Square(u32);
struct Line;
impl Shapes for Square {
    fn sides(&self) -> impl Iterator<Item = u32> {
        std::iter::repeat(self.0).take(4)
    }
    fn name(&self) -> impl Display {
        format!("square {}", self.0)
    }
}
impl Shapes for Line {
    fn sides(&self) -> impl Iterator<Item = u32> {
        [5u32].into_iter()
    }
}
fn show(shape: &impl Shapes) {
    println!("{}: {:?} {}", shape.name(), shape.sides().collect::<Vec<_>>(), shape.twice().sum::<u32>());
}

struct Tree(Vec<Tree>, u32);
impl Tree {
    fn all(&self) -> impl Iterator<Item = u32> + '_ {
        let below: Box<dyn Iterator<Item = u32>> = Box::new(self.0.iter().flat_map(|t| t.boxed()));
        std::iter::once(self.1).chain(below)
    }
    fn boxed(&self) -> Box<dyn Iterator<Item = u32> + '_> {
        Box::new(self.all())
    }
}

struct Wrap<T>(T);
trait Tells {
    fn tells(&self) -> &'static str;
}
impl<T: Send> Tells for Wrap<T> {
    fn tells(&self) -> &'static str {
        "may be sent"
    }
}
fn sent<T: Send + 'static>(x: T) -> T {
    x
}
fn takes(f: impl Fn(u8) -> u8, g: &dyn Fn() -> u8) -> u8 {
    f(g())
}

fn main() {
    let n = number();
    println!("{n} {n}");
    for e in evens(9) {
        print!("{e} ")
    }
    println!("{}", evens(5).map(|x| x as u64).sum::<u64>());
    let (a, b) = both();
    println!("{a} {b:?}");
    for w in nested(vec!["one", "three"]) {
        println!("{w}")
    }
    let add = adder(3);
    println!("{} {}", add(4), (0..3).map(adder(1)).map(|x| x * 2).fold(0, |a, b| a + b));
    println!("{:?}", holds("in holds"));
    let kept = keeps("kept");
    println!("before");
    println!("{}", kept());
    drop(keeps("never called"));
    println!("{:?} {:?}", generic("x"), generic(vec![1u8]));
    println!("{}", again(2));
    println!("{}", counted(&[1, 2, 3]).sum::<i32>());
    show(&Square(3));
    show(&Line);
    let tree = Tree(vec![Tree(vec![Tree(vec![], 3)], 2), Tree(vec![], 4)], 1);
    println!("{:?}", tree.all().collect::<Vec<_>>());
    println!("{}", Wrap(adder(2)).tells());
    println!("{}", std::thread::spawn(sent(keeps("in a thread"))).join().unwrap());
    let mut evens = evens(100);
    evens.next();
    let next = evens.next();
    println!("{next:?} {}", takes(|x| x + 1, &|| 4));
}
