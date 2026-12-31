use std::panic::Location;
#[track_caller]
fn rt() { let l = Location::caller(); println!("{}:{}", l.file().rsplit('/').next().unwrap(), l.line()); }
#[track_caller]
fn two(_: u8, _: u8) { rt() }
#[track_caller]
fn sel<F: FnOnce()>(f: F) { f() }
fn sel1<F: Fn()>(f: &F) { f() }
fn main() {
    sel(rt);
    sel1(&rt);
    let f: fn() = rt;
    f();
    let d: Box<dyn Fn()> = Box::new(rt);
    d();
    let e: Box<dyn Fn(u8, u8)> = Box::new(two);
    e(1, 2);
    [1u8].iter().for_each(|_| rt());
    Some(()).map(|()| rt());
}
