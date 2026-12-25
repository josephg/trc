// The state of a filter names its types through the future of the filter inside, whose bound says what comes out of it, as `AndThenFuture` of warp.
trait Try { type Ok; }
trait Func<A> { type Output; fn call(&self, a: A) -> Self::Output; }
trait Filter { type Extract: Send; type Future: Try<Ok = Self::Extract> + Send; fn filter(&self) -> Self::Future; }
enum State<T: Try, F: Func<T::Ok>> where F::Output: Send { First(T, F), Second(F::Output), Done }
struct AndThenFuture<T: Filter, F: Func<T::Extract>> where F::Output: Send { state: State<T::Future, F> }
struct AndThen<T, F>(T, F);
trait Base { type Future: Send; fn future(&self) -> Self::Future; }
impl<T: Filter, F: Func<T::Extract> + Clone + Send> Base for AndThen<T, F> where F::Output: Send {
    type Future = AndThenFuture<T, F>;
    fn future(&self) -> Self::Future { AndThenFuture { state: State::First(self.0.filter(), self.1.clone()) } }
}
struct Byte(u8);
impl Try for Byte { type Ok = u8; }
struct Two;
impl Filter for Two { type Extract = u8; type Future = Byte; fn filter(&self) -> Byte { Byte(2) } }
#[derive(Clone)]
struct Add(u32);
impl Func<u8> for Add { type Output = u32; fn call(&self, a: u8) -> u32 { a as u32 + self.0 } }
fn step<T: Try, F: Func<T::Ok>>(s: State<T, F>, ok: impl Fn(T) -> T::Ok) -> State<T, F> where F::Output: Send {
    match s { State::First(t, f) => State::Second(f.call(ok(t))), State::Second(_) | State::Done => State::Done }
}
// As `std::thread::spawn`, which wasm does not have.
fn sent<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(f: F) -> T { f() }
fn main() {
    let future = AndThen(Two, Add(40)).future();
    let sum = sent(move || match step(future.state, |b| b.0) { State::Second(n) => n, _ => 0 });
    println!("{sum}");
}
