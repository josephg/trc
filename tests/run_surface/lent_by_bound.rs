// The bound of a call, not its parameter, says that the argument is a `&mut`: that is lent on, whatever the other argument looks like.
#![allow(unused_braces, unused_parens, unused_unsafe, unused_must_use)]
trait Src<B> {}
impl<'b> Src<&'b mut Vec<u8>> for u8 {}
fn ev<I, B>(_: I, _: B) where I: Src<B> {}
fn two<A, I: Src<B>, B>(_: A, _: I, _: B) {}
struct M;
impl M { fn m<I: Src<B>, B>(&self, _: I, _: B) {} }
#[allow(dead_code)]
struct P<I: Src<B>, B>(I, B);
#[allow(dead_code)]
struct S<I: Src<B>, B> { i: I, b: B }
#[allow(dead_code)]
enum E<I: Src<B>, B> { T(I, B), N { i: I, b: B } }
fn g(buf: &mut Vec<u8>, x: u8, c: bool) {
    ev(1u8, buf);
    ev({ 1u8 }, buf);
    ev(if c { 1u8 } else { 2 }, buf);
    ev(match c { true => 1u8, _ => 2 }, buf);
    ev(unsafe { 1u8 }, buf);
    ev({ let y = x; y }, (buf));
    ev((|| 1u8)(), buf);
    two((), { 1u8 }, buf);
    M.m({ 1u8 }, buf);
    P(1u8, buf);
    P({ 1u8 }, buf);
    S { i: 1u8, b: buf };
    E::T(1u8, buf);
    E::N { i: { 1u8 }, b: buf };
    buf.push(2);
}
fn main() {
    let mut v = vec![];
    g(&mut v, 3, true);
    println!("{v:?}");
}
