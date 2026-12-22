macro_rules! m { ($s:expr, $f:literal) => { $s.$f } }
fn main() { m!((1, 2), 0); }
