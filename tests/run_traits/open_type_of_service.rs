// The type `R2` of the service inside is told only by the closure, and `Answer` asks for its `Error` first while the impls are only tried
// (axum's `serve`: hyper-util's connection over `tower::util::MapRequest`).
trait Service<R> { type Response; type Error; fn call(&self, r: R) -> Result<Self::Response, Self::Error>; }
struct Map<S, F>(S, F);
impl<S: Service<R2>, F: Fn(R1) -> R2, R1, R2> Service<R1> for Map<S, F> {
    type Response = S::Response;
    type Error = S::Error;
    fn call(&self, r: R1) -> Result<S::Response, S::Error> { self.0.call((self.1)(r)) }
}
trait Answer { type Output; fn answer(self) -> Self::Output; }
trait IntoAnswer { type Output; type Into: Answer<Output = Self::Output>; fn into_answer(self) -> Self::Into; }
impl<A: Answer> IntoAnswer for A { type Output = A::Output; type Into = A; fn into_answer(self) -> A { self } }
struct Conn<S>(S);
impl<S, B> Answer for Conn<S> where S: Service<u16, Response = Option<B>>, S::Error: Copy + Into<u64>, B: Into<u64> {
    type Output = Result<u64, u64>;
    fn answer(self) -> Result<u64, u64> { match self.0.call(300) { Ok(b) => Ok(b.map_or(0, Into::into)), Err(e) => Err(e.into()) } }
}
struct Add(u8);
impl Service<u8> for Add {
    type Response = Option<u32>;
    type Error = u8;
    fn call(&self, r: u8) -> Result<Option<u32>, u8> { r.checked_add(self.0).map(|x| Some(x as u32)).ok_or(r) }
}
fn serve<S>(s: S) -> Result<u64, u64> where S: Service<u8, Response = Option<u32>, Error = u8> {
    let conn = Conn(Map(s, |x: u16| x as u8));
    let into = conn.into_answer();
    into.answer()
}
fn main() {
    println!("{:?} {:?}", serve(Add(1)), serve(Add(250)));
}
