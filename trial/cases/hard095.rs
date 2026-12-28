use lab::*; fn f(o: Option<u8>) -> u8 { match o { None => panic!("no"), Some(x) => x } }
fn main() { show!(f(Some(1))); show!(f(None)); }
