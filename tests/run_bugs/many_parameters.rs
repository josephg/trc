// Lists of more than 64 parameters: diesel has 65 for its tuples of 32 columns.
use std::fmt::Debug;
trait Col { type S; fn get(self) -> Self::S; }
impl Col for u8 { type S = u16; fn get(self) -> u16 { self as u16 + 1 } }
impl Col for &str { type S = usize; fn get(self) -> usize { self.len() } }
trait Row<S> { type Last; fn row(self) -> S; fn last(&self) -> Self::Last; }
struct Many<A, Z: ?Sized>(A, Box<Z>);
macro_rules! row { ($($A:ident $B:ident $i:tt)*) => {
    impl<Z: ?Sized + Debug, $($A,)* $($B,)*> Row<($($B,)*)> for Many<($($A,)*), Z> where $($A: Col<S = $B>,)* {
        type Last = String;
        fn row(self) -> ($($B,)*) { ($(self.0.$i.get(),)*) }
        fn last(&self) -> String { format!("{:?}", self.1) }
    }
    fn sizes<$($A: Copy,)* $($B: Default,)*>(_: ($($A,)*), _: &($($B,)*)) -> usize { let _l = ($($B::default(),)*); 0 $(+ size_of::<$A>() + size_of::<$B>())* }
} }
row! {
    A0 B0 0  A1 B1 1  A2 B2 2  A3 B3 3  A4 B4 4  A5 B5 5  A6 B6 6  A7 B7 7  A8 B8 8  A9 B9 9  A10 B10 10  A11
    B11 11  A12 B12 12  A13 B13 13  A14 B14 14  A15 B15 15  A16 B16 16  A17 B17 17  A18 B18 18  A19 B19 19
    A20 B20 20  A21 B21 21  A22 B22 22  A23 B23 23  A24 B24 24  A25 B25 25  A26 B26 26  A27 B27 27  A28 B28 28
    A29 B29 29  A30 B30 30  A31 B31 31  A32 B32 32  A33 B33 33
}
fn main() {
    let t = (0u8, "x", 2u8, "xxx", 4u8, "", 6u8, "xx", 8u8, "xxxx", 10u8, "x", 12u8, "xxx", 14u8, "", 16u8, "xx", 18u8, "xxxx", 20u8, "x", 22u8, "xxx", 24u8, "", 26u8, "xx", 28u8, "xxxx", 30u8, "x", 32u8, "xxx");
    let z: Box<[u8]> = Box::new([1, 2]);
    let m = Many(t, z);
    println!("{}", m.last());
    let r = m.row();
    println!("{} {} {} {}", r.0, r.1, r.32, r.33);
    println!("{}", sizes(t, &r));
}
