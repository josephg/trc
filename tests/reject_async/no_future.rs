fn on<R>(_: impl AsyncFnOnce() -> R) {}
fn main() { on(|| 3); }
