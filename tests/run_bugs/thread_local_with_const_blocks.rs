// Thread-local values whose value has a block of constants in it, and one without content that has a destructor.
use std::cell::Cell;
struct Free(Cell<u8>); impl Free { const fn new() -> Free { Free(Cell::new(3)) } }
struct Heap { at: Cell<usize>, free: [Free; 3], over: Cell<bool> }
struct End; impl Drop for End { fn drop(&mut self) { HEAP.with(|h| h.over.set(true)); } }
thread_local! { static HEAP: Heap = const { Heap { at: Cell::new(0), free: [const { Free::new() }; 2 + 1], over: Cell::new(false) } };
  static END: End = const { End }; }
fn pop(tree: Option<Vec<u8>>) -> Option<(u8, u8)> { Some((1, tree?.pop()?)) }
fn main() { HEAP.with(|h| { h.at.set(5); println!("{} {} {}", h.at.get(), h.free[2].0.get(), h.over.get()) }); println!("{:?}", pop(Some(vec![4]))); }
