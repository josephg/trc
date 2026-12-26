// Names of fields, methods and variants that are a letter or two away from one that is there.
struct Point {
    left: u8,
    right: u8,
}
enum Shape {
    Circle(u8),
    Square { side: u8 },
    Unit,
}
impl Point {
    const ORIGIN: u8 = 1;
    fn new() -> Point {
        Point { left: 1, rigth: 2 }
    }
    fn area(&self) -> u8 {
        self.widht
    }
    fn length(&self) {}
}
fn main() {
    let p = Point::new();
    p.lenght();
    p.lft;
    Point::ORIGN;
    Shape::Circel(1);
    Shape::Unt;
    Shape::Square { sid: 1 };
    vec![1u8].psuh(1);
    p.length;
}
