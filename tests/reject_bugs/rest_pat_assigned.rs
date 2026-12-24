macro_rules! rest { ($p:pat) => { $p } }
fn main() { let d; (rest!(..), d) = (1, 2); println!("{d}"); }
