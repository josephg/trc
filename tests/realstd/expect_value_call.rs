// Calls of values learn the types of their arguments from the expected result.
trait Q {} impl Q for u8 {} impl Q for &[u8] {}
fn ld<I: Q + Copy>(_k: u8) -> impl FnMut(I) -> Result<(I, I), u8> { move |i| Ok((i, i)) }
fn bx<I: Q + Copy + 'static>(_k: u8) -> Box<dyn FnMut(I) -> Result<(I, I), u8>> { Box::new(move |i| Ok((i, i))) }
fn main() { more();
    let x: Result<(&[u8], &[u8]), u8> = ld(1)(b"012346");
    let y: Result<(&[u8], &[u8]), u8> = bx(1)(b"0123");
    println!("{:?} {:?}", x, y);
}
struct S<T>(fn(T) -> Option<T>);
trait T1 { fn n(&self) -> u8; } impl T1 for u8 { fn n(&self) -> u8 { *self } }
fn id<T>() -> impl Fn(T) -> T { |x| x }
fn opt<T>() -> fn(T) -> Option<T> { |x| Some(x) }
fn inc(x: u8) -> u8 { x + 1 }
fn more() {
    let b: Box<dyn T1> = id()(Box::new(7u8));
    assert_eq!(b.n(), 7);
    let o: Option<&dyn T1> = opt()(&9u8);
    assert_eq!(o.unwrap().n(), 9);
    let f: fn(u8) -> u8 = id()(|x| x + 1);
    assert_eq!(f(1), 2);
    let g: fn(u8) -> u8 = id()(inc);
    assert_eq!(g(1), 2);
    let l = S(opt());
    let s: Option<&[u8]> = (l.0)(&[1u8, 2]);
    assert_eq!(s.unwrap().len(), 2);
    let v: Vec<fn(&'static u8) -> Option<&'static u8>> = vec![Some, opt()];
    let u: Option<&u8> = v[1](&3);
    assert_eq!(u, Some(&3));
    let u: usize = id()(3) + 1;
    assert_eq!(u, 4);
}
