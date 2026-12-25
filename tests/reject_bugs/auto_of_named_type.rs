trait Service<R> { type Future; }
struct Work<T: Service<R>, R> { m: Option<T::Future>, s: T, r: R }
fn sent<T: Send>(_: T) {}
fn f<S, R: Send, F>(w: Work<S, R>) where S: Service<R, Future = F> + Send { sent(w); } //~ ERROR
fn main() {}
