use std::ops::*; use std::collections::BTreeMap;
fn a(m: &BTreeMap<u8, u8>, n: u8) -> usize { m.range::<u8, RangeFrom<&u8>>(&n..).count() }
fn b(m: &BTreeMap<u8, u8>, n: u8) -> usize { m.range::<u8, _>((Bound::Included(&n), Bound::Unbounded)).count() }
fn g(x: &u8, y: &u8) -> bool { let r = x..=y; r.contains(&x) && (x..).contains(&y) && (..y).contains(&x) }
fn h<'a>(x: &'a u8, y: &'a u8) -> RangeInclusive<&'a u8> { x..=y }
fn main() {}
