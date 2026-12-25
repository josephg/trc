// Ways out that end alike share their code (tails.rs): what is dropped, and in which order, must stay the same.
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};

thread_local! { static LOG: RefCell<String> = RefCell::new(String::new()); static LEFT: Cell<i32> = Cell::new(-1); static BAD: Cell<i32> = Cell::new(-1); }
fn say(s: &str) { LOG.with(|l| l.borrow_mut().push_str(s)); }
struct D(i32);
impl Drop for D {
    fn drop(&mut self) {
        say(&format!("{} ", self.0));
        if BAD.with(|b| b.get()) == self.0 { BAD.with(|b| b.set(-1)); say("! "); panic!("drop"); }
    }
}
struct P { a: D, b: D }
/// The `LEFT`th call fails.
fn step(n: i32) -> Result<D, String> { if LEFT.with(|l| { l.set(l.get() - 1); l.get() }) == 0 { Err(format!("e{n}")) } else { Ok(D(n)) } }
fn may() -> Option<i32> { if LEFT.with(|l| { l.set(l.get() - 1); l.get() }) == 0 { None } else { Some(1) } }

fn line() -> Result<i32, String> {
    let a = step(1)?; let b = step(2)?; let c = step(3)?;
    drop(b);
    let d = step(4)?; let e = step(5)?;
    let p = P { a: step(6)?, b: step(7)? };
    let f = step(8)?;
    drop(p.a);
    let g = step(9)?;
    Ok(a.0 + c.0 + d.0 + e.0 + f.0 + g.0 + p.b.0)
}
fn scalar(c: bool) -> i32 {
    let a = D(1);
    if may().is_none() { return 1; }
    let b = D(2);
    if may().is_none() { return 1; }
    if c { drop(a); }
    let d = D(3);
    if may().is_none() { return 2; }
    let e = D(4);
    if may().is_none() { return b.0 + 5; }
    if may().is_none() { return b.0 + d.0 + e.0; }
    0
}
fn loops() -> Option<i32> {
    let a = D(1);
    let mut n = 0;
    let r = 'o: loop {
        let b = D(10);
        for i in 0..2 {
            let c = D(20 + i);
            if may().is_none() { break 'o 1; }
            let d = D(30 + i);
            if may().is_none() { continue 'o; }
            if may().is_none() { break; }
            let e = D(40 + i);
            if may().is_none() { break 'o 2; }
            if may().is_none() { break 'o 2; }
            may()?;
            let f = D(50);
            may()?;
        }
        n += 1;
        if n == 2 { break 3; }
        let g = D(60);
        may()?;
        if may().is_none() { continue; }
    };
    let h = D(70);
    may()?;
    Some(r + a.0 + h.0)
}
fn generic<T>(mut make: impl FnMut(i32) -> Option<T>) -> Option<T> {
    let a = make(1)?; let b = make(2)?; let c = Some(make(3)?); let d = make(4)?;
    if let Some(c) = c { drop(c); make(5)?; }
    let e = (make(6)?, make(7)?);
    drop(e.0);
    make(8)?;
    drop(a); drop(b);
    Some(d)
}
fn temps() -> Result<usize, String> {
    let a = step(1)?;
    let n = [step(2)?, step(3)?].len() + vec![step(4)?, step(5)?, step(6)?].len();
    let c = || -> Result<i32, String> { let x = step(7)?; let y = step(8)?; let _z = &a; step(9)?; Ok(x.0 + y.0) };
    Ok(n + c()? as usize + step(10)?.0 as usize)
}
fn run(what: &str, f: &dyn Fn() -> String) {
    for bad in [-1, 1, 2, 3, 20, 30] {
        for left in 1..14 {
            LEFT.with(|l| l.set(left)); BAD.with(|b| b.set(bad)); LOG.with(|l| l.borrow_mut().clear());
            let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or("panic".into());
            println!("{what} {bad} {left}: {r} | {}", LOG.with(|l| l.borrow().clone()));
        }
    }
}
fn main() {
    std::panic::set_hook(Box::new(|_| ()));
    run("line", &|| format!("{:?}", line()));
    run("scalar", &|| format!("{:?}", scalar(false)));
    run("scalar, moved", &|| format!("{:?}", scalar(true)));
    run("loops", &|| format!("{:?}", loops()));
    run("generic", &|| format!("{:?}", generic(|n| step(n).ok()).map(|d| d.0)));
    run("generic, plain", &|| format!("{:?}", generic(|n| may().map(|_| n))));
    run("temps", &|| format!("{:?}", temps()));
}
