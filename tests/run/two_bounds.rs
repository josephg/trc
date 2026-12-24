// Two comparisons of one value with constants: those that make a range, and those that do not.
use std::hint::black_box;

fn main() {
    let mut l = vec![];
    for x in -3..=12i32 {
        let x = black_box(x);
        let mut bits = 0u32;
        let mut set = |i: u32, yes: bool| bits |= (yes as u32) << i;
        set(0, x >= 3 && x <= 8);
        set(1, x >= 3 && x >= 5);
        set(2, x <= 8 && x <= 5);
        set(3, x < 3 || x > 8);
        set(4, x > 3 || x > 8);
        set(5, x < 8 || x < 3);
        set(6, !(x > 2 && x < 9));
        set(7, x > 8 && x < 3);
        l.push(bits);
        if x > 1 && x > 4 { if x < 10 && x < 7 { l.push(1000) } }
    }
    println!("{l:?}");
}
