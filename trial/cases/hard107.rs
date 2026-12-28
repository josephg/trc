use lab::*; fn f(o: &Option<String>) -> usize { match o { Some(s) => s.len(), None => 0 } }
fn main() { let o = Some(String::from("abc")); show!(f(&o)); show!(f(&None)); show!(o.is_some()); }
