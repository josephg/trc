// What a field of type `I::Item` holds is dropped also if a closure of this very fn says what that is.
struct D(u32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct Held<I: Iterator> { _i: I, p: Option<I::Item> }
struct Two<I: Iterator>(u8, (Held<I>, u8));
struct Plain<I: Iterator>(I, Option<I::Item>);
trait T { type O; }
struct M<F>(F);
impl<R, F: Fn(u32) -> R> T for M<F> { type O = R; }
struct H<X: T> { _x: X, _o: Option<X::O> }
fn main() {
    { let mut x = (0..3).map(|x| D(x)).peekable(); println!("{}", x.peek().is_some()); }
    { let mut i = (4..6).map(|x| D(x)); let p = i.next(); let x = Two(1, (Held { _i: i, p }, 2)); println!("{} {}", x.0, x.1.0.p.is_some()); }
    { let f = |x: u32| D(x); let o = Some(f(7)); let _h = H { _x: M(f), _o: o }; println!("H"); }
    { let mut i = (1..3).map(|x| x * 2); let p = i.next(); let x = Plain(i, p); println!("{:?}", x.1); }
    { let v = vec![1u32, 2]; let mut x = v.iter().map(|x| x + 1).peekable(); println!("{:?}", x.peek()); drop(v); }
    let mut x = (8..9).map(|x| D(x)).peekable();
    x.peek();
    println!("end");
}
