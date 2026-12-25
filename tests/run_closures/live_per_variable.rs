// A closure has one type and one set of lifetimes, but it lives only where one of the variables is used that it is in now.
#[derive(Clone, Copy)]
enum Either<L, R> { Left(L), Right(R) }
impl<T, L: Iterator<Item = T>, R: Iterator<Item = T>> Iterator for Either<L, R> {
    type Item = T;
    fn next(&mut self) -> Option<T> { match self { Either::Left(l) => l.next(), Either::Right(r) => r.next() } }
}
struct Cache { list: Option<(Vec<u32>, u32)>, least: u32 }

/// The first arm lends the list to a closure, the other one changes it.
fn sum(c: &mut Cache) -> u32 {
    let least = &c.least;
    let (l, n) = if let Some((l, _)) = &c.list {
        (Either::Left(l.iter().filter_map(|x| if *x > *least { Some(*x) } else { None })), l.len())
    } else {
        c.list = Some((vec![1, 2, 3], 1));
        (Either::Right(c.list.iter().flat_map(|x| x.0.iter()).map(|x| *x + 1)), 3)
    };
    l.sum::<u32>() + n as u32
}
/// Each round makes the closure anew, that of the last one is not called any more.
fn rounds(n: usize) -> String {
    let mut s = String::new();
    let mut f;
    let mut i = 0;
    loop {
        let x = &mut s;
        if i == n { x.push('.'); return s; }
        f = move || x.push('a');
        f();
        i += 1;
    }
}
fn main() {
    let mut c = Cache { list: None, least: 1 };
    assert_eq!((sum(&mut c), sum(&mut c)), (12, 8));
    assert_eq!(rounds(3), "aaa.");
}
