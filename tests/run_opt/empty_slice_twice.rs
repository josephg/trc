// flags: -O
// A branch over a jump is turned around. What came of the way that was behind it (here: that the slice is not empty)
// was still taken for known where both ways meet, and the next loop over the slice did not ask (rayon's min_max).
use std::cmp::Ordering;

fn fold<T, F: Fn(T, T) -> T>(s: impl Iterator<Item = T>, f: &F) -> Option<T> {
    s.fold(None, |x, y| match x {
        Some(x) => Some(f(x, y)),
        None => Some(y),
    })
}
fn min<T>(f: impl Fn(&T, &T) -> Ordering) -> impl Fn(T, T) -> T {
    move |a, b| match f(&a, &b) {
        Ordering::Greater => b,
        _ => a,
    }
}

fn numbers(a: &Vec<i32>) {
    for i in 0..=a.len() {
        let s = &a[..i];
        assert_eq!(fold(s.iter(), &min(Ord::cmp)), s.iter().min());
        assert_eq!(fold(s.iter(), &min(|x, y| Ord::cmp(y, x))).copied(), s.iter().max().copied());
    }
}
fn pairs(a: &Vec<(i32, u16)>) {
    for i in 0..=a.len() {
        let s = &a[..i];
        let least = s.iter().min_by(|x, y| x.0.cmp(&y.0));
        assert_eq!(fold(s.iter(), &min(|x: &&(i32, u16), y: &&(i32, u16)| x.0.cmp(&y.0))), least);
        println!("{least:?} {:?}", s.iter().max_by(|x, y| x.0.cmp(&y.0)));
    }
}

fn main() {
    numbers(&vec![]);
    numbers(&vec![3, 1, 4, 1, 5]);
    pairs(&vec![(3, 0), (1, 1), (4, 2), (1, 3), (4, 4)]);
}
