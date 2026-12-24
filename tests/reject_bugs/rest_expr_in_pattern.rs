macro_rules! same { ($e:expr) => { $e } }
fn main() { let (same!(..), _d) = (1, 2); }
