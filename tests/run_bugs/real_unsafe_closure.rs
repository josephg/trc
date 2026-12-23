struct H(i32); impl H { unsafe fn into_kv(self) -> (i32, i32) { (self.0, self.0 + 1) } }
struct It(i32); impl It { fn dying(&mut self) -> Option<H> { self.0 += 1; if self.0 < 4 { Some(H(self.0)) } else { None } }
  fn nx(&mut self) -> Option<(i32, i32)> { self.dying().map(unsafe { |kv| kv.into_kv() }) } }
fn main() { let mut i = It(0); while let Some((a, b)) = i.nx() { println!("{a} {b}"); } let f = { |x: H| x.0 }; println!("{}", f(H(9))); }
