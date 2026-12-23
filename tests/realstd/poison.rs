use std::panic::*;
struct G<'a>(&'a str); impl Drop for G<'_> { fn drop(&mut self) { println!("{} {}", self.0, std::thread::panicking()); } }
fn main() {
  let m = std::sync::Mutex::new(1);
  let _ = catch_unwind(AssertUnwindSafe(|| { let _g = G("a"); panic!("p") }));
  let r = catch_unwind(AssertUnwindSafe(|| { let _g = m.lock().unwrap(); let _h = G("b"); panic!("poison") })); println!("{} {}", m.is_poisoned(), r.is_err());
  println!("{:?}", m.try_lock().is_ok());
  let r = catch_unwind(AssertUnwindSafe(|| { let _g = m.lock(); panic!("poison") })); println!("{} {}", m.is_poisoned(), r.is_err());
  println!("{:?}", m.try_lock().is_ok());
}
