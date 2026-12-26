// edition: 2021
// The result of an `.await` in an arm, and the arm that makes the result itself: the place for the result and the one
// that the `.await` left it in shared their room in the frame, and the copy from one to the other ran over itself.
use std::future::{ready, Future};
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};

struct Compiled<E> {
    expr: E,
    names: Vec<u64>,
}
struct Executed<E> {
    id: u64,
    expr: E,
    last: [u64; 9],
}
type Boxed<T> = Pin<Box<dyn Future<Output = Result<T, String>>>>;

trait Compile {
    type Expr;
    fn compile(self) -> Boxed<Compiled<Self::Expr>>;
}
impl Compile for bool {
    type Expr = [u64; 40];
    fn compile(self) -> Boxed<Compiled<[u64; 40]>> {
        let made = Compiled { expr: [3; 40], names: vec![4] };
        Box::pin(ready(if self { Ok(made) } else { Err("not compiled".to_string()) }))
    }
}
trait Execute {
    type Expr;
    fn execute(self) -> Boxed<Executed<Self::Expr>>;
}
impl<E: 'static> Execute for Compiled<E> {
    type Expr = E;
    fn execute(self) -> Boxed<Executed<E>> {
        Box::pin(async move { Ok(Executed { id: self.names[0], expr: self.expr, last: [2; 9] }) })
    }
}

async fn both<C: Compile>(c: C) -> Result<Executed<C::Expr>, String>
where
    Compiled<C::Expr>: Execute<Expr = C::Expr>,
{
    match c.compile().await {
        Ok(v) => v.execute().await,
        Err(e) => Err(e),
    }
}

// Awaited without a box, with results of many sizes.
async fn later<A, B>(_made: A, b: B) -> Result<B, u8> {
    ready(()).await;
    Ok(b)
}
async fn arms<A, B>(r: Result<A, u8>, b: B) -> Result<B, u8> {
    match ready(r).await {
        Ok(a) => later(a, b).await,
        Err(e) => Err(e),
    }
}
fn sizes<const A: usize, const B: usize>() {
    let numbers = std::array::from_fn(|i| i as u64);
    assert_eq!(block_on(arms::<[u64; A], [u64; B]>(Ok([7; A]), numbers)), Ok(numbers), "{A} {B}");
}

fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return r;
        }
    }
}

fn main() {
    let r = block_on(both(true)).ok().unwrap();
    assert_eq!((r.id, r.expr, r.last), (4, [3; 40], [2; 9]));
    sizes::<2, 2>();
    sizes::<4, 3>();
    sizes::<8, 5>();
    sizes::<20, 20>();
    sizes::<2, 20>();
    sizes::<44, 33>();
    assert_eq!(block_on(both(false)).err().unwrap(), "not compiled");
}
