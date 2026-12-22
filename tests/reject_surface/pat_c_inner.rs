struct B;
const K: Option<B> = None;
fn main() { match Some(B) { K => (), _ => () } }
