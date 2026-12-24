use std::cell::*; use std::sync::*;
static H: Mutex<&mut [u8]> = Mutex::new(&mut []);
const X1: &mut UnsafeCell<[i32; 0]> = UnsafeCell::from_mut(&mut []);
static M: Mutex<Vec<Cell<u8>>> = Mutex::new(Vec::new());
const O: Option<&'static Cell<u32>> = None;
static L: LazyLock<Mutex<u8>> = LazyLock::new(|| Mutex::new(3));
const fn pass(x: &Cell<u32>) -> u32 { x.get() }
const N: u32 = pass(&Cell::new(3));
struct A { x: Cell<u32>, y: &'static str }
const Y: &str = A { x: Cell::new(1), y: "abc" }.y;
const fn y(a: &A) -> &'static str { a.y }
const Y2: &str = y(&A { x: Cell::new(1), y: "abd" });
fn main() { println!("{} {N} {Y} {Y2} {:?} {}", H.lock().unwrap().len(), O.is_none(), *L.lock().unwrap()); let _ = (X1.get_mut().len(), M.lock().unwrap().len()); }
