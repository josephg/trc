// Sorting in place, `split_off*`, and the ranges of `core::range`.
use std::cell::Cell;
use std::cmp::Reverse;
use std::fmt::Debug;
#[derive(Clone, Debug, PartialEq, PartialOrd)] struct Big(u32, [u8; 40]);
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)] struct Cel(i32, #[allow(dead_code)] Tag);
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)] struct Tag(&'static str);
struct Rng(u64); impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } }
fn sum<T: Copy + Into<i64>>(v: &[T]) -> i64 { let mut h = 7i64; for x in v { h = h.wrapping_mul(1000003) ^ (*x).into(); } h }
fn up<T: PartialOrd>(v: &[T]) -> bool { v.windows(2).all(|w| w[0] <= w[1]) }
fn main() {
    let mut r = Rng(0x9e3779b97f4a7c15); let mut b = [0i32; 1500];
    for n in [0, 1, 2, 3, 7, 12, 20, 21, 32, 33, 50, 64, 100, 257, 1000, 1500] { for kind in 0..6 {
        let v = &mut b[..n]; for i in 0..n { v[i] = match kind { 0 => r.next() as i32, 1 => i as i32, 2 => -(i as i32), 3 => (r.next() % 4) as i32, 4 => (i ^ 5) as i32, _ => if i % 97 == 5 { -1 } else { (i / 3) as i32 } }; }
        let s: i64 = v.iter().map(|x| *x as i64).sum(); let calls = Cell::new(0u32);
        match kind % 3 { 0 => v.sort_unstable(), 1 => v.sort_unstable_by(|a, b| { calls.set(calls.get() + 1); b.cmp(a) }), _ => v.sort_unstable_by_key(|x| Reverse(*x)) }
        if kind % 3 != 0 { v.reverse(); } assert!(up(v) && s == v.iter().map(|x| *x as i64).sum::<i64>()); if kind == 0 || n < 2 { continue; } println!("{n} {kind} {} {}", sum(v), calls.get() < 40 * n as u32);
    } }
    let mut v: [Big; 60] = std::array::from_fn(|_| Big(r.next() as u32 % 1000, [r.next() as u8; 40])); v.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap()); println!("{}", up(&v));
    let mut v: [Cel; 30] = std::array::from_fn(|i| Cel((i as i32 * 7) % 11, Tag(["x", "y", "z"][i % 3]))); v.sort_unstable(); println!("{:?}", &v[..5]); let mut v = ["pear", "fig", "apple", "date"]; v.sort_unstable(); println!("{v:?}"); v.sort_unstable_by_key(|s| s.len()); println!("{} {}", v[0], v[3]);
    let mut v: [u16; 200] = std::array::from_fn(|_| r.next() as u16); for k in [0, 1, 77, 198, 199] { let mut w = v; let (l, m, h) = w.select_nth_unstable(k); let m = *m; assert!(l.len() == k && l.iter().all(|x| *x <= m) && h.iter().all(|x| *x >= m)); w.sort_unstable(); assert!(w[k] == m); }
    let m = *v.select_nth_unstable_by(3, |a, b| b.cmp(a)).1; let k = *v.select_nth_unstable_by_key(3, |x| Reverse(*x)).1; println!("{}", m == k); let mut z = [(); 9]; z.sort_unstable(); let mut e: [i32; 0] = []; e.sort_unstable();
    // Slices that get shorter.
    let mut s: &[i32] = &[1, 2, 3, 4, 5, 6]; println!("{:?} {:?}", s.split_off(..2), s); println!("{:?} {:?} {:?} {:?}", s.split_off(3..), s.split_off(..=9), s.split_off_first(), s.split_off_last()); println!("{s:?}");
    let mut a = [1, 2, 3, 4, 5]; let mut s = &mut a[..]; *s.split_off_first_mut().unwrap() = 10; *s.split_off_last_mut().unwrap() = 50; s.split_off_mut(1..).unwrap()[0] = 30; s[0] = 20; println!("{a:?}"); println!("{:?} {:?}", a.subslice_range(&a[1..3]), "hello".substr_range(&"hello"[1..1]));
    // New ranges.
    use std::range::{Range, RangeFrom, RangeInclusive, RangeToInclusive};
    let x = Range { start: 1, end: 4 }; let y: Range<i32> = (2..5).into(); show(x, y); println!("{:?} {:?} {}", x.iter().rev().next(), y.into_iter().sum::<i32>(), x.contains(&4)); let z = RangeInclusive::from(1..=3); println!("{z:?} {} {} {:?}", z.start, z.last, z.into_iter().size_hint()); let f = RangeFrom { start: 7u8 }; println!("{f:?} {:?}", f.into_iter().nth(3));
    println!("{:?} {:?} {:?} {}", &a[Range { start: 1, end: 3 }], &a[RangeInclusive::from(1..=1)], &a[RangeFrom { start: 4 }], &"hello"[Range { start: 1, end: 3 }]); println!("{:?} {:?}", a.get(Range { start: 3, end: 9 }), &a[RangeToInclusive { last: 1 }]);
    // The old ones.
    let mut i = 1..=3; println!("{} {} {} {}", (1..3).contains(&3), (..3).contains(&2), i.contains(&3), (..=2.5).contains(&2.5)); i.next(); i.next(); i.next(); println!("{} {} {:?} {:?}", i.is_empty(), i.contains(&3), i, (2..=5).into_inner()); println!("{} {}", ("a".."c").contains(&"b"), (2..).contains(&1)); println!("{:?}", (250u8..).take(5).last());
}
fn show(a: impl Debug + Copy, b: impl Debug + Copy) { println!("{a:?} {b:?}"); }
