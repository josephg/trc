//! Which values live for ever. rustc is asked twice: it takes this file as it stands, and refuses each function of
//! `no` and none other (E0716) when `make.sh` writes `&'static` in place of the `&` there.
use crate::cell::Cell;
use crate::ops::function::Fn;
use crate::ops::range::Range;
use crate::option::Option::{self, None, Some};
use crate::values::{make, R};

pub struct Pair {
    a: i32,
    b: Option<R>,
}
pub struct Unit;
pub enum Num {
    Some(i32),
    None,
}
pub enum Kind {
    One = 1,
    Two = 2,
}
const N: i32 = 3;
const AT: usize = 1;
const CELL: Cell<i32> = Cell::new(1);
const NO_CELL: Option<Cell<i32>> = None;
const NO_DROP: Option<R> = None;
const SOME_CELL: Option<Cell<i32>> = Some(Cell::new(1));
const SOME_DROP: Option<R> = Some(R(1));
const PAIR: (i32, u8) = (1, 2);
pub trait Has {
    const IT: Option<Cell<i32>>;
}
fn one() -> i32 {
    1
}

pub mod yes {
    use super::*;
    pub fn field_of_variant() -> &'static i32 {
        match Num::Some(1) {
            Num::Some(ref n) => n,
            Num::None => &0,
        }
    }
    pub fn field_of_other_variant() -> &'static i32 {
        match Num::None {
            Num::Some(ref n) => n,
            Num::None => &0,
        }
    }
    pub fn part_by_name() -> &'static i32 {
        &[1, 2][AT]
    }
    pub fn part_by_number(at: usize) -> &'static i32 {
        &[1, 2][at]
    }
    pub fn part_of_part(at: usize) -> &'static u8 {
        &[(1, 2u8), (3, 4)][at].1
    }
    pub fn part_by_pattern() -> &'static i32 {
        let [_, ref last] = [1, 2];
        last
    }
    pub fn of_part() -> &'static i32 {
        &((1, 2).0 + 1)
    }
    pub fn of_element() -> &'static i32 {
        &([1, 2][1usize] * 3)
    }
    pub fn copied_part() -> &'static i32 {
        &{ (1, 2).1 }
    }
    pub fn variant_of_part() -> &'static u8 {
        &((Kind::Two, 1).0 as u8)
    }
    pub fn low_by_minus_one() -> &'static i32 {
        &(-200 / -1)
    }
    pub fn number() -> &'static i32 {
        &1
    }
    pub fn sum() -> &'static i32 {
        &(1 + 2)
    }
    pub fn sum_by_name() -> &'static i32 {
        &(N + 1)
    }
    pub fn not() -> &'static bool {
        &!true
    }
    pub fn tuple() -> &'static (i32, i32) {
        &(1, 2 + 3)
    }
    pub fn negative() -> &'static i32 {
        &-(7)
    }
    pub fn compared() -> &'static bool {
        &(1 < 2)
    }
    pub fn divided() -> &'static i32 {
        &(7 / 2)
    }
    pub fn by_minus_one() -> &'static i32 {
        &(7 / -1)
    }
    pub fn float() -> &'static f64 {
        &(1.0 / 0.0)
    }
    pub fn too_great() -> &'static u8 {
        &(255 + 1)
    }
    pub fn cast() -> &'static u8 {
        &(1 as u8)
    }
    pub fn cast_of_one() -> &'static u8 {
        &(1i32 as u8)
    }
    pub fn variant() -> &'static u8 {
        &(Kind::Two as u8)
    }
    pub fn repeated() -> &'static [u8; 4] {
        &[0; 4]
    }
    pub fn slice() -> &'static [i32] {
        &[1, 2 + 3]
    }
    pub fn slices() -> &'static [&'static [i32]] {
        &[&[1], &[2, 3]]
    }
    pub fn field() -> &'static i32 {
        &(1, 2).0
    }
    pub fn field_by_name() -> &'static u8 {
        &PAIR.1
    }
    pub fn closure() -> &'static dyn Fn(i32) -> i32 {
        &|x| x
    }
    pub fn range() -> &'static Range<i32> {
        &(1..5)
    }
    pub fn no_cell() -> &'static Option<Cell<i32>> {
        &None
    }
    pub fn no_drop() -> &'static Option<R> {
        &None
    }
    pub fn no_drop_within() -> &'static Option<Option<R>> {
        &Some(None)
    }
    pub fn in_struct() -> &'static Pair {
        &Pair { a: 1, b: None }
    }
    pub fn unit() -> &'static Unit {
        &Unit
    }
    pub fn twice() -> &'static &'static i32 {
        &&(1 + 2)
    }
    pub fn empty() -> &'static mut [i32; 0] {
        &mut []
    }
    pub fn no_cell_by_name() -> &'static Option<Cell<i32>> {
        &NO_CELL
    }
    pub fn no_drop_by_name() -> &'static Option<R> {
        &NO_DROP
    }
    pub fn element() -> &'static i32 {
        &[1, 2][1usize]
    }
    pub fn block() -> &'static i32 {
        &{ 1 + 2 }
    }
}
pub mod no {
    use super::*;
    pub fn division_by_zero() {
        let x: &i32 = &(1 / 0);
    }
    pub fn least_by_minus_one() {
        let x: &i32 = &((-2147483647 - 1) / -1);
    }
    pub fn cell() {
        let x: &Cell<i32> = &CELL;
    }
    pub fn some_cell() {
        let x: &Option<Cell<i32>> = &Some(CELL);
    }
    pub fn some_cell_by_name() {
        let x: &Option<Cell<i32>> = &SOME_CELL;
    }
    pub fn some_drop_by_name() {
        let x: &Option<R> = &SOME_DROP;
    }
    pub fn of_a_trait<T: Has>() {
        let x: &Option<Cell<i32>> = &T::IT;
    }
    pub fn beside_a_cell() {
        let x: &i32 = &(CELL, 2).1;
    }
    pub fn dropped() {
        let x: &R = &make(1);
    }
    pub fn called() {
        let x: &(i32, i32) = &(1, one());
    }
    pub fn a_variable(n: i32) {
        let x: &i32 = &(n + 1);
    }
    pub fn changeable() {
        let x: &mut i32 = &mut 1;
    }
    pub fn either(b: bool) {
        let x: &i32 = &if b { 1 } else { 2 };
    }
    pub fn takes(n: i32) {
        let x: &dyn Fn() -> i32 = &move || n;
    }
}
/// These are constants as a number in them is, which has to be worked out for that.
pub mod by_value {
    use super::*;
    pub fn divisor() -> &'static i32 {
        &(6 / N)
    }
    pub fn divided_name() -> &'static i32 {
        &(N / -1)
    }
    pub fn reference_to_element() -> &'static &'static i32 {
        &&[1, 2][AT]
    }
    pub fn sum_with_element() -> &'static i32 {
        &([1, 2][AT] + 1)
    }
    pub fn pointer_cast() -> &'static *const u8 {
        &(8usize as *const i32 as *const u8)
    }
}
