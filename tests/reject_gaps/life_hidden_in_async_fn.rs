struct Ref<'a>(&'a u8);
async fn read(r: Ref) -> u8 { *r.0 } //~ ERROR implicit elided lifetime not allowed here
fn main() { let _ = read(Ref(&1)); }
