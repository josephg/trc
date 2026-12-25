// `_ = x` is `let _ = x`, also for a lock.
fn main() {
    let m = std::sync::Mutex::new(1);
    _ = m.lock(); //~ ERROR non-binding let on a synchronization lock
    _ = m.is_poisoned();
}
