// An object becomes one of a trait above its own: as a reference, a raw pointer and in a `Box`, by itself and by `as`, also where only the instance knows the types.
use std::fmt::Debug;
trait A { fn a(&self) -> i32; }
trait B { fn b(&self) -> i32; }
trait C: A + B { fn c(&self) -> i32; }
trait D: C + Debug + Send { fn d(&self) -> i32; }
trait Of<T: Default + Debug> { fn of(&self) -> String { format!("{:?}", T::default()) } }
trait Two<T: Default + Debug>: Of<i32> + Of<T> {}
#[derive(Debug)] struct S(i32);
impl Drop for S { fn drop(&mut self) { println!("drop {}", self.0) } }
impl A for S { fn a(&self) -> i32 { self.0 + 1 } }
impl B for S { fn b(&self) -> i32 { self.0 + 2 } }
impl C for S { fn c(&self) -> i32 { self.0 + 3 } }
impl D for S { fn d(&self) -> i32 { self.0 + 4 } }
impl Of<i32> for S {} impl Of<bool> for S {} impl Of<u8> for S {} impl Two<bool> for S {} impl Two<u8> for S {} impl Two<i32> for S {}
fn to_b(x: &dyn C) -> &dyn B { x }
fn boxed(x: Box<dyn D>) -> Box<dyn B> { x }
fn of<T: Default + Debug>(x: &dyn Two<T>) -> String { let y: &dyn Of<T> = x; let z = x as &dyn Of<i32>; y.of() + &z.of() }
fn main() {
    let s = S(10);
    let d: &dyn D = &s;
    let (a, b, c): (&dyn A, &dyn B, &dyn C) = (d, d, d);
    println!("{} {} {} {} {:?}", a.a(), b.b(), c.c(), d.d(), d as &dyn Debug);
    println!("{} {}", to_b(d).b(), to_b(c).b());
    let raw: *const dyn D = d;
    let up = raw as *const dyn B;
    println!("{}", unsafe { &*up }.b());
    println!("{}", boxed(Box::new(S(20))).b());
    let less: Box<dyn Debug + Send> = Box::new(S(30)); let less: Box<dyn Debug> = less; println!("{less:?}");
    println!("{} {} {}", of::<bool>(&s), of::<u8>(&s), of::<i32>(&s));
    let sent: &(dyn D + Sync) = &0i32.make(); println!("{}", (sent as &dyn C).b());
}
trait Make { fn make(self) -> M; } impl Make for i32 { fn make(self) -> M { M } }
#[derive(Debug)] struct M; impl A for M { fn a(&self) -> i32 { 1 } } impl B for M { fn b(&self) -> i32 { 2 } } impl C for M { fn c(&self) -> i32 { 3 } } impl D for M { fn d(&self) -> i32 { 4 } }
