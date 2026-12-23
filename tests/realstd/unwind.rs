use std::panic::*;
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn deep(n: usize, v: &[i32]) -> i32 { let _d = D("deep"); if n == 0 { v[std::hint::black_box(7)] } else { deep(n - 1, v) + 1 } }
fn show(r: Result<i32, Box<dyn std::any::Any + Send>>) { match r { Ok(x) => println!("ok {x}"), Err(e) => println!("err {:?} {:?}", e.downcast_ref::<&str>(), e.downcast_ref::<String>()) } }
extern "C" fn c() { let _d = D("c"); panic!("in c") }
fn main() {
    let _m = D("main");
    show(catch_unwind(|| 5));
    show(catch_unwind(|| deep(2, &[1, 2, 3])));
    show(catch_unwind(|| { let _x = D("x"); panic!("text") }));
    show(catch_unwind(|| panic!("n {}", 3)));
    show(catch_unwind(|| { let a = std::hint::black_box(i32::MAX); a + 1 }));
    show(catch_unwind(|| { let a = std::hint::black_box(3); assert!(a == 4); assert_eq!(a, 4); 1 }));
    show(catch_unwind(|| { let a = std::hint::black_box(3); assert_eq!(a, 4, "m"); 1 }));
    show(catch_unwind(|| { std::panic::panic_any("any") }));
    show(catch_unwind(|| None::<i32>.unwrap()));
    show(catch_unwind(|| Err::<i32, _>("bad").expect("e")));
    let t = std::thread::spawn(|| { let _t = D("thread"); if std::hint::black_box(true) { panic!("in thread"); } 4 });
    show(t.join());
    let t = std::thread::Builder::new().name("n1".into()).spawn(|| { let v: Vec<i32> = vec![]; v[0] }).unwrap();
    show(t.join());
    let m = std::sync::Mutex::new(1); let _ = catch_unwind(AssertUnwindSafe(|| { let _g = m.lock().unwrap(); panic!("poison") })); println!("{}", m.is_poisoned());
    let old = take_hook(); set_hook(Box::new(|i| println!("hook {} {:?}", i.location().unwrap(), i.payload_as_str())));
    show(catch_unwind(|| [1, 2][std::hint::black_box(2)])); set_hook(old);
    println!("{}", std::thread::panicking());
    match std::env::args().count() { 2 => c(), 3 => { struct E; impl Drop for E { fn drop(&mut self) { panic!("again") } } let _e = E; panic!("first") } 4 => { resume_unwind(Box::new(3)) } _ => {} }
    let v = vec![1]; println!("{}", v[std::hint::black_box(1)]);
}
