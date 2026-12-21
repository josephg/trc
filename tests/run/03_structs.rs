// Structs, tuple structs, tuples, nested aggregates, copies, methods, struct update.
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
struct Point {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
struct Rect {
    min: Point,
    max: Point,
}

struct Meters(i64);
struct Marker;

#[derive(Clone, Copy)]
struct Mixed {
    a: u8,
    b: u64,
    c: u16,
    d: bool,
    e: i32,
    f: (u8, i64),
}

impl Point {
    const ORIGIN: Point = Point { x: 0, y: 0 };

    fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
    fn add(self, o: Point) -> Point {
        Point { x: self.x + o.x, y: self.y + o.y }
    }
    fn translate(&mut self, dx: i32, dy: i32) {
        self.x += dx;
        self.y += dy;
    }
    fn dot(&self, o: &Point) -> i64 {
        self.x as i64 * o.x as i64 + self.y as i64 * o.y as i64
    }
    fn show(&self) {
        p(self.x as i64);
        p(self.y as i64);
    }
}

impl Rect {
    fn area(&self) -> i32 {
        (self.max.x - self.min.x) * (self.max.y - self.min.y)
    }
    fn center(&self) -> Point {
        let s = self.min.add(self.max);
        Point::new(s.x / 2, s.y / 2)
    }
}

impl Meters {
    fn get(&self) -> i64 {
        self.0
    }
}
impl Marker {
    fn value(&self) -> i64 {
        77
    }
}

fn divmod(a: i64, b: i64) -> (i64, i64) {
    (a / b, a % b)
}

fn main() {
    let mut a = Point::new(3, 4);
    let b = a; // copy: must not alias
    a.translate(10, 20);
    a.show();
    b.show();
    p(a.dot(&b));
    nl();

    // Every field read on the right happens before the store.
    a = Point { x: a.y, y: a.x };
    a.show();
    let c = Point { x: 1, ..a };
    c.show();
    Point::ORIGIN.show();
    nl();

    let mut r = Rect { min: Point { x: 1, y: 2 }, max: Point { x: 11, y: 22 } };
    p(r.area() as i64);
    r.center().show();
    r.max.translate(5, 0);
    r.min = r.max.add(Point { y: -30, x: -20 });
    p(r.area() as i64);
    r.min.show();
    nl();

    p(Meters(42).get());
    p(Marker.value());
    let m = Mixed { a: 200, b: 0xffff_ffff_ff, c: 65535, d: true, e: -7, f: (9, -10) };
    let n = Mixed { a: m.a - 1, d: !m.d, ..m };
    p(n.a as i64);
    p(n.b as i64);
    p(n.c as i64);
    p(n.d as i64);
    p(n.e as i64);
    p(n.f.0 as i64);
    p(n.f.1);
    nl();

    let (q, rem) = divmod(47, 6);
    p(q);
    p(rem);
    let mut t = (1i64, (2i64, 3u8), true);
    t.1.0 = 50;
    t.0 += t.1.0;
    p(t.0);
    p(t.1.1 as i64);
    let Point { x, y: why } = c;
    p(x as i64);
    p(why as i64);
    let grid = [[Point::new(1, 2); 3]; 2];
    p(grid[1][2].y as i64);
    nl();
}
