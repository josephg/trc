use lab::*; struct W(String); impl Deref for W { type Target = str; fn deref(&self) -> &str { show!("deref"); &self.0 } }
fn second() -> &'static str { show!("second"); "abc" }
fn main() { let w = W(String::from("w")); let a = [&w, second()]; show!(a[0].len(), a[1].len()); }
