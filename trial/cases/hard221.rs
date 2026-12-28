use lab::*; fn app<A, B>(a: A, f: impl FnOnce(A) -> B) -> B { f(a) }
fn main() { let n = app(app(3u8, |x| Some(x)), |o| o.map(|x| x as usize + 1)).unwrap(); show!(n.pow(2)); }
