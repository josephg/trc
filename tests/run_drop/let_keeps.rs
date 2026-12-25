// What a `let` keeps ends behind the variables of that `let` and before those that were there earlier, so it may borrow from these also with a `Drop`: here and for the borrow checker.
struct Tells<'a>(&'a str);
impl Drop for Tells<'_> {
    fn drop(&mut self) { println!("{} ends", self.0); }
}
struct Two {
    a: String,
    b: String,
}
fn name(s: &str) -> String { s.to_string() }

fn in_a_block() {
    let first = name("first");
    let one = &Tells(&first);
    let second = name("second");
    let (two, _last) = (&mut Tells(&second), Tells("last"));
    println!("{} {}", one.0, two.0);
}
fn parts() -> usize {
    let mut w = Two { a: name("abc"), b: name("de") };
    let l = &mut w.a.drain(1..);
    drop(w.b);
    println!("{:?}", l.next());
    l.count()
}
fn leaves(early: bool) -> Option<usize> {
    let a = name("a");
    let l = &Tells(&a);
    let b = name("b");
    let _m = &Tells(&b);
    if early { return None; }
    Some(l.0.len())
}
fn nested() {
    let a = name("outer");
    let n = {
        let b = name("inner");
        let l = &Tells(&b);
        let k = &Tells(&a);
        l.0.len() + k.0.len()
    };
    let _ = &Tells(&a);
    let ref r = Tells(&a);
    println!("{n} {}", r.0);
}
fn main() {
    in_a_block();
    println!("{}", parts());
    println!("{:?} {:?}", leaves(true), leaves(false));
    nested();
    let a = name("main");
    let _l = &Tells(&a);
}
