// Demands with `for<'a>` that bounds, impls and `impl Trait` meet.
trait Visit<T> { fn visit(&mut self, x: T) -> usize; }
struct Count(usize);
impl Visit<&str> for Count { fn visit(&mut self, x: &str) -> usize { self.0 += x.len(); self.0 } }
impl<'a> Visit<(&'a u8, &'a [u8])> for Count { fn visit(&mut self, x: (&'a u8, &'a [u8])) -> usize { *x.0 as usize + x.1.len() } }
fn as_object<F: Fn(&u8) -> u8>(f: F) -> u8 { let g: &dyn Fn(&u8) -> u8 = &f; g(&3) }
fn boxed<'f, F>(f: F) -> Box<dyn for<'a> Fn(&'a str, &'a str) -> &'a str + 'f> where F: for<'a> Fn(&'a str, &'a str) -> &'a str + 'f { Box::new(f) }
fn passes<F>(f: F) -> usize where F: Fn(&[u8]) -> usize { twice(&f) + twice(f) }
fn twice(f: impl Fn(&[u8]) -> usize) -> usize { f(&[1]) + f(&[1, 2]) }
fn gives() -> impl Fn(&str) -> &str { |s| s.trim() }
fn compose<A, B>(a: A, b: B) -> impl Fn(&u8) -> u8 where A: Fn(&u8) -> u8, B: Fn(&u8) -> u8 { move |x| b(&a(x)) }
trait Handler { fn run(&self, x: &u8) -> u8; }
impl<F: Fn(&u8) -> u8> Handler for F { fn run(&self, x: &u8) -> u8 { self(x) } }
trait Named: for<'a> Fn(&'a u8) -> u8 {}
impl<T: Fn(&u8) -> u8> Named for T {}
fn named(f: &impl Named) -> u8 { let g: &dyn Fn(&u8) -> u8 = f; g(&9) }
fn free<'a, F: FnOnce(&'a str) -> &'a str>(f: F, x: &'a str) -> &'a str { f(x) }
struct Frame(u32);
fn imp(cb: &mut dyn FnMut(&Frame) -> bool) -> bool { cb(&Frame(3)) }
fn un<F: FnMut(&Frame) -> bool>(mut cb: F) -> bool { imp(&mut cb) }
fn main() {
    let mut sum = 1;
    let is = un(|f| { sum += f.0; sum > 3 });
    println!("{is} {sum}");
    let mut count = Count(1);
    let v: &mut dyn for<'a> Visit<&'a str> = &mut count;
    println!("{} {}", v.visit("ab"), v.visit(&String::from("c")));
    let v: &mut dyn for<'a> Visit<(&'a u8, &'a [u8])> = &mut count;
    println!("{}", v.visit((&4, &[1, 2])));
    println!("{} {}", as_object(|x| x + 1), as_object(u8::clone));
    println!("{}", boxed(|a, b| if a.len() > b.len() { a } else { b })("one", "three"));
    println!("{} {}", passes(|l| l.len()), passes(<[u8]>::len));
    println!("[{}]", gives()(" x "));
    println!("{}", compose(|x| x + 1, compose(|x| x * 2, u8::clone))(&5));
    let all: Vec<Box<dyn Handler>> = vec![Box::new(|x: &u8| x + 1), Box::new(compose(|x| *x, |x| x * 3))];
    println!("{:?}", all.iter().map(|h| h.run(&2)).collect::<Vec<_>>());
    println!("{}", named(&|x: &u8| *x));
    println!("{}", free(|s| &s[1..], "abc"));
}
