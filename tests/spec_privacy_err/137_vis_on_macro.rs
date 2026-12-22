// -: `pub` on `macro_rules!`
pub macro_rules! m { () => { 1 } } //~
fn main() { m!(); }
