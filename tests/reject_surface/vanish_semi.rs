macro_rules! m { () => {}; (x) => { 5 } }
fn a() -> u8 { m! { x } m! {} ; }
fn main() { a(); }
