// From an object to one of a trait above it that has no fns: nothing in the table of the first leads to it.
trait Mark {}
trait Low: Mark { fn n(&self) -> u32; }
trait High: Low + Mark { fn m(&self) -> u32; }
struct S(u32);
impl Mark for S {}
impl Low for S { fn n(&self) -> u32 { self.0 } }
impl High for S { fn m(&self) -> u32 { self.0 + 1 } }
impl Drop for S { fn drop(&mut self) { println!("dropped {}", self.0) } }
fn main() {
    let high: Box<dyn High> = Box::new(S(3));
    println!("{} {}", high.n(), high.m());
    let mark: Box<dyn Mark> = high;
    println!("{}", std::mem::size_of_val(&*mark));
    drop(mark);
    let low: Box<dyn Low> = Box::new(S(4)) as Box<dyn High>;
    println!("{}", low.n());
}
