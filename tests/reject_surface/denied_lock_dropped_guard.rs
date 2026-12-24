use std::sync::RwLock;
fn main() {
    let m = RwLock::new(1);
    let _ = m.read().unwrap(); //~ ERROR
}
