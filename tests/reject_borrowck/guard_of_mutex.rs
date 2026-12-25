// E0597
use std::sync::Mutex;
fn main() {
    let guard;
    {
        let m = Mutex::new(1);
        guard = m.lock().unwrap(); //~ ERROR
    }
    println!("{guard}");
}
