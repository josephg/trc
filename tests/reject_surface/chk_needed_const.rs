struct Fail<T>(T);
impl<T> Fail<T> { const C: () = panic!(); }
fn bad<T>() { Fail::<T>::C }
fn other() { bad::<u8>() }
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn main() { if ON.load(std::sync::atomic::Ordering::Relaxed) { other() } }
