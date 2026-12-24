macro_rules! m { () => { break 'a; } }
fn main() { 'a: loop { m!(); } }
