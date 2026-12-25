// Enums with `repr(i128)` and `repr(u128)`: small discriminants, and such as differ in one half only.
use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::mem::{discriminant, size_of};

#[repr(u128)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
enum Bit { #[default] None = 0, Low = 1, Next, Mid = 1 << 63, High = 1 << 64, Two = (1 << 64) + 1, Top = 1 << 127, Last = u128::MAX }
const BITS: [(Bit, u128); 8] = [(Bit::None, 0), (Bit::Low, 1), (Bit::Next, 2), (Bit::Mid, 1 << 63), (Bit::High, 1 << 64), (Bit::Two, (1 << 64) + 1), (Bit::Top, 1 << 127), (Bit::Last, u128::MAX)];

#[repr(i128)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sum { Min(String) = i128::MIN, After, Minus(u8, u64) = -1, Zero, Wide { a: u128 } = 1 << 100, }

#[repr(i128)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Small { A = -3, B, C = 7 }

#[repr(u128)]
#[derive(Clone, Copy, PartialEq, Debug)]
enum One { Only = 5 << 70 }

struct Seen(Vec<u8>);
impl Hasher for Seen { fn write(&mut self, b: &[u8]) { self.0.extend(b); } fn finish(&self) -> u64 { 0 } }

fn number(b: Bit) -> u32 { match b { Bit::None => 0, Bit::Low => 1, Bit::Next => 2, Bit::Mid => 3, Bit::High => 4, Bit::Two => 5, Bit::Top => 6, Bit::Last => 7 } }
fn same<T>(a: &T, b: &T) -> bool { discriminant(a) == discriminant(b) }
fn some<T: Copy>(x: T, yes: bool) -> Option<T> { if yes { Some(x) } else { None } }
const fn known(b: Bit) -> u128 { match b { Bit::Top => b as u128, Bit::High => 3, _ => 0 } }
const TOP: u128 = known(Bit::Top);
static KEPT: [Option<Bit>; 3] = [Some(Bit::High), None, Some(Bit::Top)];

fn main() {
    assert!(size_of::<Bit>() == 16 && size_of::<Small>() == 16 && size_of::<Option<Small>>() == 16 && size_of::<One>() == 16);
    for (i, (b, v)) in BITS.iter().copied().enumerate() {
        assert_eq!((b as u128, b as i128, b as u8, number(b)), (v, v as i128, v as u8, i as u32));
        assert_eq!(unsafe { std::mem::transmute::<Bit, u128>(b) }, v);
        for (j, (c, w)) in BITS.iter().copied().enumerate() {
            assert_eq!((b == c, same(&b, &c), b.cmp(&c), b.partial_cmp(&c)), (i == j, i == j, v.cmp(&w), v.partial_cmp(&w)));
        }
        let mut h = Seen(vec![]);
        b.hash(&mut h);
        assert_eq!(h.0, v.to_ne_bytes());
        assert_eq!((some(b, true), some(b, false)), (Some(b), None));
    }
    assert_eq!(BITS.iter().map(|b| b.0).collect::<HashSet<_>>().len(), 8);
    assert_eq!(format!("{:?} {:?} {:?}", discriminant(&Bit::Top), discriminant(&Small::B), discriminant(&Some(1))), "Discriminant(170141183460469231731687303715884105728) Discriminant(-2) Discriminant(1)");
    assert_eq!((TOP, Bit::default(), KEPT[0], KEPT[1], KEPT[2]), (1 << 127, Bit::None, Some(Bit::High), None, Some(Bit::Top)));

    let l = [Sum::Min("min".into()), Sum::After, Sum::Minus(3, 4), Sum::Zero, Sum::Wide { a: 9 }];
    for (i, a) in l.iter().enumerate() {
        for (j, b) in l.iter().enumerate() { assert_eq!((a == b, a.cmp(b), same(a, b)), (i == j, i.cmp(&j), i == j)); }
        let tag = unsafe { *(a as *const Sum as *const i128) };
        assert_eq!(tag, [i128::MIN, i128::MIN + 1, -1, 0, 1 << 100][i]);
        let told = match a.clone() { Sum::Min(s) => s.len(), Sum::After => 1, Sum::Minus(a, b) => a as usize * b as usize, Sum::Zero => 0, Sum::Wide { a } => a as usize };
        assert_eq!(told, [3, 1, 12, 0, 9][i]);
        let o = Some(a.clone());
        assert!(o.is_some() && o.as_ref() == Some(a));
    }
    let mut x = l[0].clone();
    if let Sum::Min(s) = &mut x { s.push('!'); }
    assert_eq!(x.cmp(&l[0]), Ordering::Greater);
    x = Sum::Wide { a: 1 };
    assert!(matches!(x, Sum::Wide { a: 1 }));

    for s in [Small::A, Small::B, Small::C] { assert_eq!((some(s, true), some(s, false), s as i128, s as i64), (Some(s), None, s as i64 as i128, [-3, -2, 7][(s as i64 + 3).min(2) as usize])); }
    assert_eq!((One::Only as u128, same(&One::Only, &One::Only), Some(One::Only)), (5 << 70, true, Some(One::Only)));
    println!("ok");
}
