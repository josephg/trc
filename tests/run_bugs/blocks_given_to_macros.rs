// Blocks that a macro got, in places where they are over, and where something may go on with them.
macro_rules! drops {
    ($a:expr) => {
        1
    };
}
macro_rules! places {
    ($a:block, $b:expr, $c:expr) => {
        drops!({ $a $b; $a.count_ones(); $a? ; $a })
            + drops!(match 1 { 1 => $a 2 => $b, 3 => $a.max(3), _ => $c * 3 })
            + drops!({ $c % 7 })
            + drops!({ $c - $a })
            + drops!({ $a - 1 })
            + drops!(1 + $a * 3)
            + drops!({ let x = $a % 7; x })
            + drops!({ -$a % 7 })
    };
}
fn main() {
    println!("{}", places!({ 5 }, if true { 1 } else { 2 }, 4 + 1));
    println!("{}", places!({ 5 }, { 1 }, { 4 }.max(1)));
}
