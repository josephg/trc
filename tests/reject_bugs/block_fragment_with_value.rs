macro_rules! two { ($a:expr, $b:expr) => { $a $b }; }
fn main() { let s = 1; two!({ s + 1 }, { () }); }
