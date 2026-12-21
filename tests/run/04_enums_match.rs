// Enums and patterns: nested, literals, ranges, or-patterns, bindings, guards, binding modes.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone, Copy)]
enum Color {
    Red,
    Green = 5,
    Blue,
}

#[derive(Clone, Copy)]
enum Shape {
    Empty,
    Circle(i32),
    Rect { w: i32, h: i32 },
    Tagged(Color, u8, i64),
}

enum MaybeShape {
    Nothing,
    Just(Shape),
    Pair(Shape, Shape),
}

use Shape::{Circle, Empty};

const LIMIT: i32 = 100;

impl Shape {
    fn area(&self) -> i64 {
        match self {
            Empty => 0,
            Circle(r) => 3 * (*r as i64) * (*r as i64),
            Self::Rect { w, h } => *w as i64 * *h as i64,
            Shape::Tagged(_, scale, base) => *scale as i64 * *base,
        }
    }
    fn grow(&mut self) {
        match self {
            Circle(r) => *r += 1,
            Shape::Rect { w, .. } => {
                *w *= 2;
            }
            Shape::Tagged(c, ..) => *c = Color::Blue,
            Empty => {}
        }
    }
}

fn nested(m: &MaybeShape) -> i64 {
    match m {
        MaybeShape::Nothing => 0,
        MaybeShape::Just(Circle(0)) => 1,
        MaybeShape::Just(Circle(r)) if *r < 0 => 2,
        MaybeShape::Just(Circle(_)) => 3,
        MaybeShape::Just(Shape::Tagged(Color::Red | Color::Blue, n @ 1..=9, _)) => 10 + *n as i64,
        MaybeShape::Just(Shape::Tagged(_, _, big)) if *big > 1000 => *big,
        MaybeShape::Just(_) => 4,
        MaybeShape::Pair(Circle(a), Circle(b)) | MaybeShape::Pair(Shape::Rect { w: a, .. }, Circle(b)) => {
            (*a as i64) * 1000 + *b as i64
        }
        MaybeShape::Pair(x, y) => x.area() + y.area(),
    }
}

fn ints(n: i32) -> i64 {
    match n {
        -5 => 1,
        0 => 2,
        1 | 2 | 3 => 3,
        LIMIT => 4,
        10..=19 => 5,
        m if m % 2 == 0 => m as i64 * 10,
        i32::MIN..=-1 => 6,
        other => other as i64,
    }
}

fn chars(c: char, up: bool) -> char {
    match (c, up) {
        ('a'..='z', true) => (c as u8 - 32) as char,
        ('0', _) | (_, false) => c,
        (_, true) => '?',
    }
}

fn dense(op: u8) -> i64 {
    // Jump-table shaped.
    match op {
        0 => 11,
        1 => 7,
        2 => 93,
        3 => 4,
        4 => 55,
        5 => 61,
        6 => 70,
        7 => 8,
        b'A' => 1000,
        _ => -1,
    }
}

fn first_circle(shapes: &[Shape]) -> i32 {
    let mut i = 0;
    while i < shapes.len() {
        if let Circle(r) = shapes[i] {
            return r;
        }
        i += 1;
    }
    -1
}

fn main() {
    p(Color::Red as i64);
    p(Color::Green as i64);
    p(Color::Blue as u8 as i64);
    nl();

    let mut s = [Empty, Circle(3), Shape::Rect { w: 4, h: 5 }, Shape::Tagged(Color::Red, 3, 7)];
    for i in 0..4 {
        p(s[i].area());
        s[i].grow();
        p(s[i].area());
    }
    p(first_circle(&s) as i64);
    nl();

    p(nested(&MaybeShape::Nothing));
    p(nested(&MaybeShape::Just(Circle(0))));
    p(nested(&MaybeShape::Just(Circle(-4))));
    p(nested(&MaybeShape::Just(Circle(4))));
    p(nested(&MaybeShape::Just(s[3])));
    p(nested(&MaybeShape::Just(Shape::Tagged(Color::Green, 3, 1001))));
    p(nested(&MaybeShape::Just(Shape::Tagged(Color::Green, 3, 1000))));
    p(nested(&MaybeShape::Pair(Circle(7), Circle(8))));
    p(nested(&MaybeShape::Pair(s[2], Circle(9))));
    p(nested(&MaybeShape::Pair(Circle(1), s[2])));
    nl();

    p(ints(-5));
    p(ints(0));
    p(ints(2));
    p(ints(100));
    p(ints(15));
    p(ints(40));
    p(ints(-7));
    p(ints(41));
    put(chars('q', true) as u8);
    put(chars('q', false) as u8);
    put(chars('0', true) as u8);
    put(chars('#', true) as u8);
    nl();

    for op in 0..10 {
        p(dense(op));
    }
    p(dense(65));
    nl();

    // while let, ref mut, matching through & patterns, bool match.
    let mut cur = Circle(3);
    while let Circle(n) = cur {
        p(n as i64);
        cur = if n == 0 { Empty } else { Circle(n - 1) };
    }
    let mut pair = (10i64, 20i64);
    let (ref mut l, ref r) = pair;
    *l += *r;
    p(pair.0);
    let &(a, _) = &pair;
    p(a);
    p(match a > 5 {
        true => 1,
        false => 0,
    });
    nl();
}
