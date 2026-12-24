// Comparisons and paths that `unused_comparisons` and `path_statements` say nothing about.
#![deny(unused_comparisons, path_statements)]
struct S { a: u8 }
fn unit() {}
macro_rules! same { ($a:expr, $b:expr) => { $a >= $b } }
fn main() {
    let (u, i, w, s) = (255u8, -1i32, 7u64, S { a: 1 });
    println!("{} {} {} {}", u >= 255, u > 254, u <= 0, 0 < u);
    println!("{} {} {}", i >= 0, 0 > i, i8::MAX > 126);
    println!("{} {} {}", w < 1, 1 <= w, w + 1 > 0 + 1);
    println!("{} {} {}", same!(u, 1), u as i16 >= 0, u != 0);
    println!("{}", s.a > 0 && s.a < 2);
    unit();
    let r = { let y = 3; y };
    println!("{r}");
}
