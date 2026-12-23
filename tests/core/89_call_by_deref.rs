// From crates.io: call by deref.
#[derive(Clone, Copy)] struct Cond(fn() -> bool); impl std::ops::Deref for Cond { type Target = fn() -> bool; fn deref(&self) -> &fn() -> bool { &self.0 } }
struct F2<F>(Box<F>); impl<F> std::ops::Deref for F2<F> { type Target = F; fn deref(&self) -> &F { &self.0 } } impl<F> std::ops::DerefMut for F2<F> { fn deref_mut(&mut self) -> &mut F { &mut self.0 } }
fn main() { let c: Option<Cond> = Some(Cond(|| true)); println!("{}", c.map_or(false, |c| c())); let k = 5; let f = F2(Box::new(|x: i32, y: i32| x * y + k)); println!("{} {}", f(3, 4), (f)(1, 1)); let r = std::rc::Rc::new(|x: &str| x.len()); println!("{}", r("abc"));
  let mut n = 0; let mut g = F2(Box::new(|x: i32| { n += x; n })); g(3); println!("{}", g(4)); let d: std::rc::Rc<dyn Fn(i32) -> i32> = std::rc::Rc::new(move |x| x + k); println!("{}", d(1) + (&d)(2)); }
