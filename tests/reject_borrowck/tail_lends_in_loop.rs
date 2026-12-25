// E0597
// Values of the last expression of a block end after its variables, in the body of a `for` too.
use std::sync::{Mutex, MutexGuard};
fn held(l: &Mutex<Option<u32>>) -> MutexGuard<'_, Option<u32>> { l.lock().unwrap() }
fn main() {
    for k in [Mutex::new(Some(1))] {
        let k = k;
        if let Some(x) = held(&k).take() { println!("{x}"); } //~ ERROR
    }
}
