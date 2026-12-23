// The methods and adapters of Iterator, with what they do in odd cases: ties, order of the calls, iterators that go on after `None`.
use std::cell::Cell;
use std::cmp::Ordering;
use std::iter::{self, FusedIterator};
use std::ops::ControlFlow;
/// Gives `None` at every third call.
#[derive(Clone, Debug)] struct Holes(u32);
impl Iterator for Holes { type Item = u32; fn next(&mut self) -> Option<u32> { self.0 += 1; if self.0 % 3 == 0 || self.0 > 9 { None } else { Some(self.0) } } }
#[derive(Default, Debug, Clone, PartialEq)] struct Bag { n: usize, a: [i32; 12] }
impl Extend<i32> for Bag { fn extend<I: IntoIterator<Item = i32>>(&mut self, i: I) { for x in i { self.a[self.n] = x; self.n += 1; } } }
impl FromIterator<i32> for Bag { fn from_iter<I: IntoIterator<Item = i32>>(i: I) -> Bag { let mut b = Bag::default(); b.extend(i); b } }
impl Bag { fn show(&self) { println!("{:?}", &self.a[..self.n]); } }
fn bag(i: impl Iterator<Item = i32>) { i.collect::<Bag>().show() }
fn fused(_: &impl FusedIterator) {}
fn exact(i: impl ExactSizeIterator + Clone) { println!("len {} {:?}", i.len(), i.size_hint()); }
fn main() {
    let v = [3, 1, 4, 1, 5, 9, 2, 6];
    let it = || v.iter().copied();
    bag(it().skip_while(|x| *x != 4)); bag(it().map_while(|x| if x < 5 { Some(x * 2) } else { None })); bag(it().scan(0, |s, x| { *s += x; if *s > 20 { None } else { Some(*s) } }));
    let seen = Cell::new(0); bag(it().inspect(|x| seen.set(seen.get() + *x)).take(3)); println!("{}", seen.get());
    bag(it().rev().inspect(|x| seen.set(*x)).filter(|x| x % 2 == 0)); println!("{}", seen.get());
    bag((1..4).cycle().take(10)); println!("{:?} {}", (0..0).cycle().next(), (0..3).cycle().size_hint() == (usize::MAX, None));
    bag([[1, 2], [3, 4]].into_iter().flatten()); bag([Some(1), None, Some(3)].into_iter().flatten().rev()); bag((1..4).flat_map(|n| 0..n)); bag((1..4).flat_map(|n| 0..n).rev());
    let mut f = (1..5).flat_map(|n| (0..n).map(move |k| n * 10 + k)); println!("{:?} {:?} {:?} {:?}", f.next(), f.next_back(), f.next(), f.size_hint()); println!("{} {:?}", f.clone().count(), f.last());
    let mut h = Holes(0); println!("{:?} {:?} {:?} {:?}", h.next(), h.next(), h.next(), h.next()); let mut h = Holes(0).fuse(); println!("{:?} {:?} {:?} {:?} {:?}", h.next(), h.next(), h.next(), h.next(), h); fused(&h);
    println!("{:?} {:?}", Holes(0).flat_map(|x| 0..x).count(), Holes(0).map(|x| 0..x).flatten().size_hint());
    let mut i = it(); println!("{} {:?}", i.by_ref().take(3).sum::<i32>(), i.next()); let mut i = it(); println!("{:?} {:?} {}", (&mut i).nth(2), (&mut i).next_back(), (&mut i).len());
    let (a, b): (Bag, Bag) = it().partition(|x| x % 2 == 1); a.show(); b.show();
    println!("{:?} {:?}", it().try_fold(0i8, |a, x| a.checked_add(x as i8)), it().try_fold(100i8, |a, x| a.checked_add(x as i8 * 9)));
    println!("{:?} {:?}", it().try_rfold(0, |a, x| if x == 5 { Err(a) } else { Ok(a + x) }), it().try_rfold(0, |a, x| Ok::<i32, ()>(a * 2 + x)));
    let mut i = it(); println!("{:?} {:?}", i.try_for_each(|x| if x > 4 { ControlFlow::Break(x) } else { ControlFlow::Continue(()) }), i.next());
    println!("{:?} {:?} {:?}", it().reduce(|a, b| a * 10 + b), iter::empty::<i32>().reduce(|a, _| a), it().find_map(|x| if x > 4 { Some(x as f32 / 2.0) } else { None }));
    // Of equal ones the last is the greatest and the first the least.
    let p = [(1, 'a'), (3, 'b'), (3, 'c'), (1, 'd')]; let log = Cell::new(0u64);
    println!("{:?} {:?} {:?} {:?}", p.iter().max_by_key(|x| x.0), p.iter().min_by_key(|x| x.0), p.iter().max_by(|x, y| { log.set(log.get() * 100 + (x.1 as u64 - 96) * 10 + y.1 as u64 - 96); x.0.cmp(&y.0) }), p.iter().min_by(|x, y| x.0.cmp(&y.0)));
    println!("{} {:?} {:?}", log.get(), [1.5, -2.0, 0.5].iter().copied().max_by(|a: &f64, b| a.total_cmp(b)), [f64::NAN, 1.0].iter().max_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal)));
    let (a, b): (Bag, Bag) = it().map(|x| (x, -x)).unzip(); a.show(); b.show(); let ((a, b), c): ((Bag, Bag), Bag) = it().map(|x| ((x, x + 1), x + 2)).unzip(); println!("{} {} {}", a.a[7], b.a[7], c.a[7]);
    let (a, b, c): (Bag, Bag, Bag) = it().map(|x| (x, x * x, -x)).collect(); println!("{:?} {:?} {:?}", a, b, c);
    println!("{} {} {} {:?} {:?}", it().product::<i32>(), v.iter().product::<i32>(), [0.5f32, 4.0].iter().product::<f32>(), [Some(2), Some(5)].into_iter().product::<Option<i32>>(), [Ok(2), Err('x'), Ok(5)].into_iter().sum::<Result<i32, char>>());
    println!("{:?} {:?} {:?} {:?}", it().partial_cmp(it()), [1.0, f32::NAN].iter().partial_cmp(&[1.0, 2.0]), [1, 2].iter().partial_cmp(&[1, 2, 3]), [2].iter().partial_cmp(&[1, 2, 3]));
    println!("{} {} {} {} {} {}", it().eq(v), it().ne(1..3), (1..3).lt(1..4), (1..3).le(1..3), (1..3).gt(1..4), [f32::NAN].iter().ge(&[f32::NAN]));
    println!("{} {} {}", ["a", "b"].iter().eq(["a", "b"].iter()), [1u8, 2].into_iter().map(Some).eq([Some(1), Some(2)]), iter::empty::<i32>().eq([]));
    // Sources.
    bag(iter::once(5).chain(iter::empty()).chain(iter::repeat(7).take(2)).chain(iter::repeat_n(8, 2))); let mut n = 0; bag(iter::from_fn(|| { n += 1; if n < 4 { Some(n) } else { None } })); bag(iter::successors(Some(1), |x: &i32| x.checked_mul(10)).skip(5)); bag(iter::repeat_with(|| { n *= 2; n }).take(3)); bag(iter::once_with(|| n).collect::<Bag>().a.into_iter().take(1)); bag(iter::zip([1, 2], [3, 4]).map(|(a, b)| a * b)); bag(iter::chain([1, 2], [3]));
    exact([1, 2, 3].iter().inspect(|_| {})); exact([1, 2, 3].iter().fuse()); exact(iter::repeat_n('x', 4)); exact(iter::once(1)); exact(Some(3).into_iter()); exact([1, 2, 3, 4, 5].iter().step_by(2));
    let mut p = it().peekable(); if let Some(x) = p.peek_mut() { *x = 30; } println!("{:?} {:?} {:?} {:?}", p.next(), p.next_if(|x| *x > 1), p.next_if_eq(&1), p.next_if_map(|x| if x == 4 { Ok('4') } else { Err(x) })); println!("{:?} {:?} {:?}", p.next_if_map_mut(|x| { *x += 1; None::<()> }), p.peek().copied(), p.clone().count());
    println!("{:?} {:?} {:?}", (0..3).scan(1, |_, x| Some(x)), Holes(1).skip_while(|_| true), Holes(1).cycle()); println!("{:?} {:?}", (0..2).flat_map(|_| 0..1), [Some(1)].iter().flatten().count());
    let mut u = (); u.extend([(), ()]); [(), ()].into_iter().collect::<()>();
    let d: iter::Rev<iter::Chain<std::ops::Range<i32>, iter::Empty<i32>>> = (1..3).chain(iter::empty()).rev(); bag(d);
}
