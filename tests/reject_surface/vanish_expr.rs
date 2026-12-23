macro_rules! none { () => {}; (x) => { 5 } }
fn a() -> u8 { 5 none! {} }
fn main() { a(); }
