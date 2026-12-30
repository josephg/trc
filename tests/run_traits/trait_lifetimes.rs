// Traits with lifetimes as parameters: in objects that bind them, beside types and constants, with associated types that
// have some of their own.
use std::fmt::Debug;

trait Parse<'i> {
    type Out: Debug;
    fn parse(&self, text: &'i str) -> Option<(Self::Out, &'i str)>;
    fn twice(&self, text: &'i str) -> Option<(Self::Out, Self::Out)> {
        let (a, rest) = self.parse(text)?;
        let (b, _) = self.parse(rest)?;
        Some((a, b))
    }
}
struct Word;
impl<'i> Parse<'i> for Word {
    type Out = &'i str;
    fn parse(&self, text: &'i str) -> Option<(&'i str, &'i str)> {
        let text = text.trim_start();
        let end = text.find(' ').unwrap_or(text.len());
        (end > 0).then(|| text.split_at(end))
    }
}
struct Number;
impl<'i> Parse<'i> for Number {
    type Out = u32;
    fn parse(&self, text: &'i str) -> Option<(u32, &'i str)> {
        let (word, rest) = Word.parse(text)?;
        Some((word.parse().ok()?, rest))
    }
}
fn all<'i, P: Parse<'i>>(parser: P, mut text: &'i str) -> Vec<P::Out> {
    let mut out = vec![];
    while let Some((one, rest)) = parser.parse(text) {
        out.push(one);
        text = rest;
    }
    out
}

// Bound by the object, one given from outside, and one left out.
trait Visit<'a, T: ?Sized> {
    fn visit(&mut self, what: &'a T) -> usize;
}
struct Longest<'a>(&'a str);
impl<'a> Visit<'a, str> for Longest<'a> {
    fn visit(&mut self, what: &'a str) -> usize {
        if what.len() > self.0.len() {
            self.0 = what
        }
        self.0.len()
    }
}
struct Count(usize);
impl<'a, T: ?Sized> Visit<'a, T> for Count {
    fn visit(&mut self, _: &'a T) -> usize {
        self.0 += 1;
        self.0
    }
}
fn for_any(visitor: &mut dyn for<'a> Visit<'a, str>) -> usize {
    let short = String::from("made here");
    visitor.visit(&short) + visitor.visit("static")
}
fn for_one<'a>(visitor: &mut (dyn Visit<'a, str> + 'a), text: &'a str) -> usize {
    text.split(',').map(|part| visitor.visit(part)).sum()
}
fn boxed<'a>() -> Vec<Box<dyn Visit<'a, str> + 'a>> {
    vec![Box::new(Count(10)), Box::new(Longest(""))]
}
struct Holds<'a> {
    all: Vec<Box<dyn for<'b> Visit<'b, [u8]> + 'a>>,
    call: fn(&mut dyn for<'c> Visit<'c, str>) -> usize,
}

trait Lend<'s, T, const N: usize> {
    type Item<'t, U>
    where
        Self: 't,
        U: 't,
        T: 's;
    const SIZE: usize = N * 2;
    fn lend<'t, U: Copy>(&'t self, with: &'t U, from: &'s T) -> Self::Item<'t, U>;
}
struct Pair<A>(A);
impl<'s, A, T: 's, const N: usize> Lend<'s, T, N> for Pair<A> {
    type Item<'t, U>
        = (&'t A, U, &'s T, [u8; N])
    where
        Self: 't,
        U: 't,
        T: 's;
    fn lend<'t, U: Copy>(&'t self, with: &'t U, from: &'s T) -> (&'t A, U, &'s T, [u8; N]) {
        (&self.0, *with, from, [N as u8; N])
    }
}
fn size<'s, T, const N: usize, L: Lend<'s, T, N>>(_: &L, _: &'s T) -> usize {
    L::SIZE
}

trait Above<'a>: Visit<'a, str> {
    fn name(&self) -> &'a str;
}
impl<'a> Above<'a> for Longest<'a> {
    fn name(&self) -> &'a str {
        self.0
    }
}
fn above<'a>(it: &mut dyn Above<'a>, text: &'a str) -> &'a str {
    it.visit(text);
    it.name()
}

fn main() {
    println!("{:?} {:?}", all(Word, "a bc def"), all(Number, "1 22 x"));
    println!("{:?} {:?}", Word.twice("one two"), Number.twice("7 8 9"));
    let boxed_parser: Box<dyn for<'i> Parse<'i, Out = u32>> = Box::new(Number);
    println!("{:?}", boxed_parser.parse(&String::from("42 rest")).map(|x| x.0));
    println!("{}", for_any(&mut Count(0)));
    let text = String::from("a,bbb,cc");
    let mut longest = Longest("");
    println!("{} {}", for_one(&mut longest, &text), longest.0);
    for mut one in boxed() {
        println!("{}", one.visit("xyz"));
    }
    let mut holds = Holds { all: vec![Box::new(Count(1)), Box::new(Count(5))], call: for_any };
    let sum: usize = holds.all.iter_mut().map(|x| x.visit(&[1, 2])).sum();
    println!("{} {}", sum, (holds.call)(&mut Count(3)));
    let (pair, five) = (Pair("in"), 5u64);
    println!("{:?}", Lend::<_, 3>::lend(&pair, &'c', &five));
    println!("{}", size::<_, 4, _>(&pair, &five));
    println!("{}", above(&mut Longest("ab"), "abcd"));
}
