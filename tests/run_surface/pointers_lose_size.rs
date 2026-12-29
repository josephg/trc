// Pointers of the library, and pointers in them, as pointers to something without a size.
use std::{cell::{Cell, RefCell}, fmt::Debug, pin::Pin, rc::{Rc, Weak}, sync::{Arc, Mutex}};
struct Loud(u8);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0) } }
trait Tell { fn tell(&self) -> u8; }
impl Tell for Loud { fn tell(&self) -> u8 { self.0 } }
struct Tail<T: ?Sized> { before: u16, value: T }
fn list<const N: usize>(l: [u8; N]) -> Rc<[u8]> { Rc::new(l) }
fn object<T: Debug + 'static>(x: T) -> Arc<dyn Debug> { Arc::new(x) }
fn main() {
    let a: Rc<dyn Tell> = Rc::new(Loud(1));
    let weak: Weak<dyn Tell> = Rc::downgrade(&a);
    println!("{} {}", a.tell(), weak.upgrade().unwrap().tell());
    drop(a);
    println!("{}", weak.upgrade().is_none());
    println!("{:?} {:?}", list([1, 2, 3]), list([]));
    println!("{:?} {:?}", object("text"), object(vec![Some(1.5)]));
    let shared: Rc<RefCell<dyn Tell>> = Rc::new(RefCell::new(Loud(2)));
    println!("{}", shared.borrow().tell());
    let lock: Arc<Mutex<[u32]>> = Arc::new(Mutex::new([4, 5]));
    lock.lock().unwrap()[1] += 1;
    println!("{:?}", lock.lock().unwrap());
    let pinned: Pin<Box<dyn Tell>> = Box::pin(Loud(3));
    println!("{}", pinned.tell());
    let cell: &Cell<[u8]> = &Cell::new([7, 8]);
    println!("{}", cell.as_slice_of_cells()[1].get());
    let tail: Rc<Tail<[u8]>> = Rc::new(Tail { before: 9, value: [1, 2] });
    println!("{} {:?}", tail.before, &tail.value);
    let made: Vec<Rc<dyn Fn(u8) -> u8>> = vec![Rc::new(|x| x + 1), Rc::new(u8::count_zeros_twice)];
    println!("{:?}", made.iter().map(|f| f(6)).collect::<Vec<_>>());
    let text: Rc<str> = "abc".into();
    println!("{text}");
}
trait Twice { fn count_zeros_twice(self) -> u8; }
impl Twice for u8 { fn count_zeros_twice(self) -> u8 { self.count_zeros() as u8 * 2 } }
