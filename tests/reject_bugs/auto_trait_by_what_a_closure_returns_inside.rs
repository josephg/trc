// `Buffered` is only `Send` if the closure returns a `Result`.
trait Source { type Item; }
trait TrySource {}
impl<S: Source<Item = Result<T, E>>, T, E> TrySource for S {}
struct Iter<I>(I);
impl<I: Iterator> Source for Iter<I> { type Item = I::Item; }
struct Buffered<S>(S, *const u8);
unsafe impl<S: TrySource> Send for Buffered<S> {}
fn send<T: Send>(_: T) {}
fn main() {
    #[rustfmt::skip]
    let _ = { let inner = (Buffered(Iter([1u8].into_iter().map(|b| b)), std::ptr::null()), 1); send(move || { let _by_ref = &inner; }) }; //~ ERROR
}
