// `?` on everything that is `Try`, and into other kinds of types.
use std::cell::Cell; use std::ops::ControlFlow; use std::task::Poll;
struct D<'a>(&'a Cell<u32>, u32); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() + self.1) } }
fn find(l: &[i32], want: i32) -> ControlFlow<usize> { for (i, x) in l.iter().enumerate() { check(i, *x, want)?; } ControlFlow::Continue(()) }
fn check(i: usize, x: i32, want: i32) -> ControlFlow<usize, i32> { if x == want { ControlFlow::Break(i) } else { ControlFlow::Continue(x) } }
fn drops<'a>(c: &'a Cell<u32>, stop: bool) -> ControlFlow<D<'a>, D<'a>> { let a = D(c, 1); let b = if stop { ControlFlow::Break(D(c, 10)) } else { ControlFlow::Continue(D(c, 100)) }; let x: D = b?; drop(a); ControlFlow::Continue(D(c, x.1 * 10)) }
fn into_poll(r: Result<u8, u8>) -> Poll<Result<u32, u32>> { let x = r?; Poll::Ready(Ok(x as u32 + 1)) }
fn into_stream(r: Result<u8, u8>) -> Poll<Option<Result<u32, u32>>> { let x = r?; if x == 0 { return Poll::Ready(None); } Poll::Ready(Some(Ok(x as u32))) }
fn next(p: Poll<Option<Result<u8, u8>>>) -> Result<Poll<Option<u8>>, u64> { let x = p?; Ok(x) }
fn text(p: Poll<Result<&'static str, &'static str>>) -> Poll<Result<usize, &'static str>> { let s = match p? { Poll::Ready(s) => s, Poll::Pending => return Poll::Pending }; Poll::Ready(Ok(s.len())) }
fn walk(n: u32, f: &mut dyn FnMut(u32) -> ControlFlow<&'static str>) -> ControlFlow<&'static str> { if n > 0 { walk(n - 1, f)?; f(n)?; walk(n - 1, f)?; } ControlFlow::Continue(()) }
fn mixed(a: Option<u8>, b: Result<u8, ()>) -> Option<u8> { let f = |x: u8| -> Result<u8, ()> { let y = b?; Ok(x + y) }; f(a?).ok() }
fn main() {
    assert!(find(&[1, 2, 3], 3) == ControlFlow::Break(2) && find(&[1], 3).is_continue() && find(&[1, 3], 3).break_value() == Some(1));
    let c = Cell::new(0); { let r = drops(&c, true); assert!(c.get() == 1 && r.is_break()); } assert!(c.get() == 11);
    c.set(0); { let r = drops(&c, false); assert!(c.get() == 101); let ControlFlow::Continue(d) = r else { panic!() }; assert!(d.1 == 1000); } assert!(c.get() == 1101);
    assert!(into_poll(Ok(4)) == Poll::Ready(Ok(5)) && into_poll(Err(4)) == Poll::Ready(Err(4)));
    assert!(into_stream(Ok(4)) == Poll::Ready(Some(Ok(4))) && into_stream(Ok(0)) == Poll::Ready(None) && into_stream(Err(1)) == Poll::Ready(Some(Err(1))));
    assert!(next(Poll::Ready(Some(Err(3)))) == Err(3) && next(Poll::Ready(Some(Ok(3)))) == Ok(Poll::Ready(Some(3))) && next(Poll::Ready(None)) == Ok(Poll::Ready(None)) && next(Poll::Pending) == Ok(Poll::Pending));
    assert!(text(Poll::Ready(Ok("abc"))) == Poll::Ready(Ok(3)) && text(Poll::Ready(Err("no"))) == Poll::Ready(Err("no")) && text(Poll::Pending).is_pending());
    let mut n = 0; assert!(walk(3, &mut |x| { n += x; if x == 3 { ControlFlow::Break("three") } else { ControlFlow::Continue(()) } }) == ControlFlow::Break("three") && n == 7);
    assert!(mixed(Some(1), Ok(2)) == Some(3) && mixed(None, Ok(2)) == None && mixed(Some(1), Err(())) == None);
    let f = ControlFlow::<u8, u16>::Continue(3); assert!(f.map_continue(|x| x + 1).continue_value() == Some(4) && f.map_break(|x| x + 1) == ControlFlow::Continue(3));
}
