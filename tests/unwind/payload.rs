// Also with abort.
// What a caught panic holds, and the hook.
use std::{any::Any, panic::{self, catch_unwind, AssertUnwindSafe}};
struct S(i32);
#[derive(Debug)] struct Big { a: u8, b: String }
fn kind(e: &(dyn Any + Send)) -> String {
    if let Some(s) = e.downcast_ref::<&'static str>() { format!("str {s:?}") } else if let Some(s) = e.downcast_ref::<String>() { format!("String {s:?}") }
    else if let Some(s) = e.downcast_ref::<S>() { format!("S {}", s.0) } else if let Some(s) = e.downcast_ref::<i32>() { format!("i32 {s}") } else { format!("other") }
}
fn go<R>(f: impl FnOnce() -> R) { match catch_unwind(AssertUnwindSafe(f)) { Ok(_) => println!("ok"), Err(e) => println!("{}", kind(&*e)) } }
#[track_caller] fn here(x: Option<u8>) -> u8 { x.unwrap() }
fn all() {
    let (z, v, n) = (std::hint::black_box(0usize), vec![1, 2, 3], std::hint::black_box(None::<u8>));
    go(|| panic!()); go(|| panic!("text")); go(|| panic!("one {}", z)); go(|| panic!("{z}")); go(|| panic!("{}", "abc")); go(|| panic!("a {{}} b"));
    go(|| v[z + 7]); go(|| [1u8, 2][z + 2]); go(|| 5 / z); go(|| 5 % z); go(|| 255u8 + (z as u8 + 1)); go(|| 1usize << (z + 64)); go(|| z - 1); go(|| -(i32::MIN + z as i32)); go(|| (i32::MIN + z as i32) / (z as i32 - 1));
    go(|| n.unwrap()); go(|| n.expect("why")); go(|| here(n)); go(|| Err::<u8, _>("bad").unwrap()); go(|| Err::<u8, _>(4).expect("e")); go(|| Ok::<u8, u8>(4).unwrap_err());
    go(|| unreachable!()); go(|| unreachable!("x")); go(|| unreachable!("x {z}")); go(|| todo!()); go(|| todo!("t")); go(|| todo!("t {z}")); go(|| unimplemented!()); go(|| unimplemented!("u")); go(|| unimplemented!("u {}", z));
    go(|| assert!(z == 1)); go(|| assert!(z == 1, "msg")); go(|| assert!(z == 1, "msg {z}")); go(|| assert_eq!(z, 1)); go(|| assert_eq!(z, 1, "m {}", 2)); go(|| assert_ne!(z, 0)); go(|| assert_eq!("a", "b"));
    go(|| &"héllo"[z + 2..]); go(|| &v[z + 5..]); go(|| &v[..z + 9]); go(|| &v[z + 2..z + 1]); go(|| std::cell::RefCell::new(1)); go(|| { let c = std::cell::RefCell::new(1); let _a = c.borrow_mut(); let _b = c.borrow_mut(); });
    go(|| panic::panic_any(S(4))); go(|| panic::panic_any(5i32)); go(|| panic::panic_any("st")); go(|| panic::panic_any(String::from("owned"))); go(|| panic::resume_unwind(Box::new(S(9)))); go(|| panic!("{:?}", Big { a: 1, b: "x".into() }));
}
fn main() {
    all();
    println!("-- hook");
    panic::set_hook(Box::new(|i| { let l = i.location().unwrap(); println!("hook {}:{} {:?} | {}", l.line(), l.column(), i.payload_as_str(), kind(i.payload())); }));
    all();
    let mut n = 0; for _ in 0..2000 { n += catch_unwind(|| panic!("x")).is_err() as u32; if n == 2 { panic::set_hook(Box::new(|_| {})); } } println!("{n}");
    drop(panic::take_hook()); go(|| panic!("again"));
    let old = panic::take_hook(); panic::set_hook(Box::new(move |i| { println!("info {i}"); old(i); println!("after"); })); go(|| panic!("both {}", 1)); go(|| panic::panic_any(S(1)));
    struct P; impl Drop for P { fn drop(&mut self) { println!("panicking {}", std::thread::panicking()); let r = catch_unwind(|| panic!("inner")); println!("inner {} {}", r.is_err(), std::thread::panicking()); } }
    println!("{}", std::thread::panicking()); go(|| { let _p = P; panic!("outer") }); println!("{}", std::thread::panicking());
}
