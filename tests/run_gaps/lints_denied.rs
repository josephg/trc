// Lints that are denied, in a program that gives no reason for them.
#![deny(warnings, unused, nonstandard_style, unsafe_code)]
use std::fmt;

struct Point { x: i32, y: i32 }
impl Point {
    const ORIGIN: Point = Point { x: 0, y: 0 };
    fn new(x: i32, y: i32) -> Self { Self { x, y } }
    fn norm(&self) -> i32 { self.x.abs() + self.y.abs() }
}
impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "({}, {})", self.x, self.y) }
}

enum Shape { Dot(Point), Line { from: Point, to: Point }, Nothing }
trait Area { fn area(&self) -> i32; fn name(&self) -> &'static str { "shape" } }
impl Area for Shape {
    fn area(&self) -> i32 {
        match self {
            Shape::Dot(p) if p.x == 0 => 0,
            Shape::Dot(_) => 1,
            Shape::Line { from, to } => from.norm() + to.norm(),
            Shape::Nothing => 0,
        }
    }
}

struct Grid<const N: usize> { cells: [u8; N] }
const SIZE: usize = 3;
impl Default for Grid<SIZE> { fn default() -> Self { Grid { cells: [7; SIZE] } } }

macro_rules! twice { ($e:expr) => { helper($e) + helper($e) } }
fn helper(n: i32) -> i32 { n + 1 }

#[must_use]
fn checked(n: i32) -> Option<i32> { n.checked_mul(2) }

#[allow(dead_code)]
fn allowed() { let not_used = 1; { #![allow(unused_variables)] let x = not_used; } }

mod inner {
    pub fn seen() -> u8 { hidden() }
    fn hidden() -> u8 { WIDTH }
    const WIDTH: u8 = 9;
}

fn slices(v: &[u8]) -> u8 {
    match (v,) {
        ([] | [0 | 1..=255] | [_, ..],) => v.len() as u8,
    }
}

fn swapped(p: (i32, i32)) -> i32 {
    match p {
        (a, _) | (_, a) if a > 10 => a,
        (1 | 2, 3 | 4) => 5,
        _ => 0,
    }
}

fn main() {
    let shapes = [Shape::Dot(Point::new(1, 2)), Shape::Line { from: Point::ORIGIN, to: Point::new(3, -4) }, Shape::Nothing];
    for s in &shapes { println!("{} {}", s.name(), s.area()); }
    if let Shape::Dot(p) = &shapes[0] { println!("{p}"); }
    let mut total = 0;
    for i in 0..SIZE { total += Grid::<SIZE>::default().cells[i] as i32; }
    println!("{total} {}", twice!(4));
    let _ = checked(3);
    println!("{:?} {}", checked(4), inner::seen());
    println!("{} {}", slices(&[1, 2]), slices(&[]));
    println!("{} {}", swapped((1, 11)), swapped((2, 3)));
    const WIDE: i32 = 5;
    println!("{WIDE}");
}
