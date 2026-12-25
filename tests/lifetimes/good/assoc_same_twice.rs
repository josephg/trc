struct P<'a, 'b>(&'a str, &'b str);
trait Tr { type Out; fn get(&self) -> Self::Out; }
impl<'a> Tr for P<'a, 'a> { type Out = &'a str; fn get(&self) -> &'a str { if self.0.len() > 1 { self.0 } else { self.1 } } }
fn main() { let s = String::from("ab"); let r = { let t = "c"; P(&s, t).get() }; println!("{}", r); }
