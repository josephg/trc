// The fields of a struct are of an associated type, of which a bound says what it is, as the `Worker` of tower.
trait Service<R> { type Future; fn go(&self, r: R) -> Self::Future; }
struct Work<T: Service<R>, R> { last: Option<(R, T::Future)>, s: T }
struct Buffer<R, F>(std::sync::mpsc::Receiver<(R, F)>);
impl<R, F: 'static> Buffer<R, F> {
    fn new<S>(s: S, r: R) -> F where S: Service<R, Future = F> + Send + 'static, F: Send, R: Copy + Send + 'static {
        let mut w = Self::pair(s);
        sent(move || { w.last = Some((r, w.s.go(r))); w }).last.unwrap().1
    }
    fn pair<S: Service<R, Future = F>>(s: S) -> Work<S, R> { Work { last: None, s } }
}
struct Add(u32);
impl Service<u32> for Add { type Future = String; fn go(&self, r: u32) -> String { format!("{}", self.0 + r) } }
// As `std::thread::spawn`, which wasm does not have.
fn sent<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(f: F) -> T { f() }
fn main() { println!("{}", Buffer::new(Add(3), 4u32)); }
