// Each error is told, and nothing that only follows from one.
struct Point {
    x: u8,
    y: u8,
}

fn pair<A, B>(_: A, _: B) -> u8 {
    0
}

fn first(p: Point) -> u16 {
    let _a: u8 = "one";
    let b = missing;
    b.method();
    let c = b + 1;
    c.other();
    let _d: u8 = pair::<u8, u16>("x", 1);
    let _e: u8 = pair(|x: u8, y: u8| x == "y", y_missing);
    let _f = Point { x: "no", y: 1 };
    let _g: [u8; 2] = ["no", 1];
    match p.x {
        0 => "zero",
        1 => 1,
        _ => 'c',
    };
    if p.y { }
    p.z;
    p.w()
}

fn second() {
    let mut l: Vec<u8> = Vec::new();
    l.push("text");
    l.push(1);
    l.pusch(2);
    for i in 0..3 {
        let _ = i == "x";
        nowhere(i);
    }
    let Some(_n) = l.pop() else { return 5 };
    while l.len() { }
}

fn main() {
    first(Point { x: 1, y: 2 });
    second(3);
}
