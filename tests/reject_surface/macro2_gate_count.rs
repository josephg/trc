macro_rules! m { ($($x:tt)*) => { ${count($x)} } }
fn main() { m!(a); }
