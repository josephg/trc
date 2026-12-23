// `None?`, `None.unwrap_or(x)`: what a name of one token stands for is not made where the whole goes.
use std::cmp::Ordering::{self, *};
#[derive(Clone, Copy, PartialEq, Debug)] struct Big { a: u64, b: [u64; 3] }
const BIG: Big = Big { a: 1, b: [2, 3, 4] };
#[derive(Clone, Copy, PartialEq)] enum Wide { Empty, Full([u64; 4]) } use Wide::*;
impl Wide { fn small(self) -> u8 { match self { Empty => 9, Full(_) => 8 } } }
impl std::ops::Add for Wide { type Output = u8; fn add(self, o: Wide) -> u8 { self.small() * 10 + o.small() } }
fn a() -> Option<u8> { let v = None?; Some(v) }
fn b() -> Option<u64> { let v = None?; Some(v) }
fn c() -> Option<Big> { let v = None?; Some(v) }
fn main() {
    let x = 77u8; let v = None.unwrap_or(5u8); let y = 78u8; assert!(v == 5 && x == 77 && y == 78);
    let w = BIG.a; let z = BIG.b[1]; let e = Empty.small(); assert!(w == 1 && z == 3 && e == 9 && x == 77 && y == 78);
    let q = None == Some(3u64); let r = Empty == Full([1; 4]); let s = BIG == BIG; assert!(!q && !r && s && x == 77 && y == 78);
    let q = Empty + Full([1; 4]); let r = Empty != Empty; let q2 = None < Some(1u8); assert!(q == 98 && !r && q2 && x == 77 && y == 78);
    let o: Ordering = Less.reverse(); let p: Option<u8> = None.or(Some(3)); assert!(o == Greater && p == Some(3));
    let t = (None.unwrap_or(1u8), Empty.small(), BIG.b[2]); assert!(t == (1, 9, 4)); let u = [Empty.small(), None.unwrap_or(2)]; assert!(u == [9, 2]);
    assert!(a() == None && b() == None && c() == None && x == 77 && y == 78);
}
