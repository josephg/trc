type Never = [(); panic!()];
fn main() { let x: Option<Never> = None; }
