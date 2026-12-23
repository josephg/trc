// Slices, objects, closures called by value, structs with a last field of no known size.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); if self.0 % 10 == 7 { resume_unwind(Box::new(self.0)); } } }
fn boom() -> i32 { resume_unwind(Box::new(0)) }
struct U<T: ?Sized> { a: D, b: D, t: T }
impl<T: ?Sized> Drop for U<T> { fn drop(&mut self) { print!("U "); if self.a.0 == 3 { boom(); } } }
fn once(f: impl FnOnce() -> i32) -> i32 { let _z = D(90); f() + 1 }
fn boxed(f: Box<dyn FnOnce() -> i32>) -> i32 { f() }
fn mt(mut f: impl FnMut() -> i32) -> i32 { f(); f() }
fn t(n: &str, f: impl FnOnce()) { print!("{n}: "); let r = catch_unwind(AssertUnwindSafe(f)); println!("{}", match r { Ok(()) => "ok".to_string(), Err(e) => format!("caught {:?}", e.downcast_ref::<i32>()) }); }
fn main() {
    for k in [1, 7] { for n in 0..4usize {
        t("vec", || { let mut v: Vec<D> = (0..n as i32).map(|i| D(i * 10 + 5)).collect(); v.push(D(k)); v.push(D(2)); let _w = D(4); });
        t("trunc", || { let mut v: Vec<D> = (0..5).map(|i| D(if i == 3 { k } else { i })).collect(); v.truncate(n); print!("| "); });
        t("slice", || { let v: Box<[D]> = (0..5).map(|i| D(if i == n as i32 { k } else { i })).collect(); let _y = v; });
    } }
    t("clear", || { let mut v = vec![D(7), D(1)]; v.clear(); });
    t("collect", || { let _v: Vec<D> = (0..5).map(|i| if i == 3 { D(boom()) } else { D(i) }).collect(); });
    t("push", || { let mut v = vec![D(1)]; v.push(D(2)); v.push(D(boom())); });
    t("map", || { let v = vec![D(1), D(2), D(3)]; v.into_iter().for_each(|d| if d.0 == 2 { boom(); }); });
    t("retain", || { let mut v: Vec<D> = (1..6).map(D).collect(); v.retain(|d| { if d.0 == 4 { boom(); } d.0 % 2 == 0 }); });
    t("clone", || { #[derive(Clone)] struct Q(std::rc::Rc<D>, i32); let v = vec![Q(std::rc::Rc::new(D(1)), 1); 3]; let _w: Vec<Q> = v.iter().map(|q| { let q = q.clone(); if q.1 == 9 { boom(); } q }).collect(); boom(); });
    let d = D(1); t("once", || { once(move || { let _x = &d; boom() }); });
    let d = D(1); t("once drop", || { once(move || { drop(d); boom() }); });
    let d = D(1); t("mut", || { mt(move || { print!("[{}] ", d.0); boom() }); });
    let d = D(1); let e = D(2); t("box", || { boxed(Box::new(move || { let _x = &d; drop(e); boom() })); });
    let d = D(1); t("ref", || { let f = move || { let _x = &d; boom() }; let r: &dyn Fn() -> i32 = &f; r(); });
    t("unsized", || { let _x: Box<U<[u8]>> = Box::new(U { a: D(3), b: D(4), t: [1, 2] }); }); t("unsized", || { let _x: Box<U<dyn std::any::Any>> = Box::new(U { a: D(1), b: D(4), t: D(17) }); });
    t("rc", || { let a = std::rc::Rc::new((D(1), D(7), D(3))); let _b = a.clone(); drop(a); print!("| "); });
    t("option", || { let mut o = Some(D(1)); let x = o.take(); let _y = o.insert(D(7)); drop(x); }); t("replace", || { let mut a = D(6); let _b = std::mem::replace(&mut a, D(2)); boom(); });
    t("sort", || { let mut v: Vec<D> = [5, 3, 8, 1].map(D).into(); v.sort_by(|a, b| { if a.0 == 8 || b.0 == 8 { boom(); } a.0.cmp(&b.0) }); });
    t("string", || { let _s = String::from("x") + &boom().to_string(); });
}
