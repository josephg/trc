// Widths and precisions that name variables or arguments, in all ways, and beside values that do.
fn main() {
    let (x, y, w) = (1, 2.5, 6);
    println!("{x} {} {y:?} {x:>4} {0}", 7);
    println!("{x:w$} {y:.*} {y:.1$}", 1, 2);
    println!("{x:>1$}|{:>1$}", 3, 5);
    println!("{0:x$}|{x:0$}", 4);
    println!("{y:w$.x$}|{y:>1$.0$}", 2, 8);
    println!("{:.*}|{:w$.*}|{y:.*}", 1, y, 2, y, 3);
    println!("{:>1$}|{:0w$}|{:#0w$x}", w, 9, 10, w = w);
    println!("{a:>b$}|{a:>1$}|{0}", 3, b = 4, a = w);
    let s = format!("{y:w$.x$}{s}", s = "é"); println!("{s:>12}|{s:.2}");
    let n = 12; println!("{0:n$}|", 3);
    let p = 1; println!("{y:.p$}|{y:.*}", 2);
    println!("{:x>5}|{:}>4}|{:?>3}|{:b^7b}|{:E<4}", 1, 2, 3, 5, 6);
    println!("{:x<8x}|{:#?}|{:02X?}|{{}}{:$>4}", 255, (), [10, 11], 7);
}
