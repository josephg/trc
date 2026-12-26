// What several steps find of one mistake is told once.
struct Point {
    x: u32,
    y: u32,
}

impl Default for Point {
    fn default() -> Self {
        Point { x: 1, y: 2 }
    }
}

fn lost_comma() -> Point {
    Point { x: 5..Default::default() }
}

fn block(n: u32) {
    let _x = {
        if n == 0 {
            break 1;
        }
        break 2;
    };
}

fn count(main: fn()) {
    let f = |_: (), f: fn()| f;
    let _f = f(main);
}

fn closure(p: &Point) {
    || p.z()
}

fn arms(n: u32) -> u32 {
    let x = match n {
        1 => 'b',
        _ => 42,
    };
    x
}

fn main() {}
