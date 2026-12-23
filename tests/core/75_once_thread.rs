// What syn and proc-macro2 use of std's threads: `Once`, and which thread this is.
use std::sync::{Once, OnceState};
use std::thread::{self, ThreadId};
static INIT: Once = Once::new();
static mut N: u32 = 0;
struct Bound<T> { value: T, id: ThreadId }
impl<T> Bound<T> { fn new(value: T) -> Self { Bound { value, id: thread::current().id() } } fn get(&self) -> Option<&T> { if thread::current().id() == self.id { Some(&self.value) } else { None } } }
fn init() -> u32 { INIT.call_once(|| unsafe { N += 7 }); unsafe { N } }
fn main() {
    assert!(!INIT.is_completed());
    assert_eq!((init(), init()), (7, 7));
    assert!(INIT.is_completed());
    INIT.wait();
    let (o, s) = (Once::new(), String::from("moved"));
    let mut got = None;
    o.call_once_force(|p: &OnceState| { assert!(!p.is_poisoned()); got = Some(s); });
    o.call_once(|| unreachable!());
    println!("{got:?} {o:?}");
    let b = Bound::new(5);
    println!("{:?} {:?} {:?}", b.get(), b.id, thread::current());
    let t = thread::current();
    assert!(t.clone().id() == t.id() && t.name() == Some("main"));
}
