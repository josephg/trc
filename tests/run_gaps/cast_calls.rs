// The numbers in a call that is cast are `i32`, but not if something else says what they are.
use std::fmt::Debug;
trait A { fn v(&self) -> i64; }
impl A for i32 { fn v(&self) -> i64 { 1 } }
impl A for u32 { fn v(&self) -> i64 { 2 } }
trait Only {}
impl Only for u32 {}
trait One { fn one(&self) -> i64; }
impl One for u32 { fn one(&self) -> i64 { 3 } }
fn only<T: Only>(x: T) -> Box<T> { Box::new(x) }
fn main() {
    assert_eq!((Box::new(300) as Box<dyn A>).v(), 1);
    assert_eq!((only(300) as Box<dyn One>).one(), 3);
    let x = 300;
    assert_eq!((&x as &dyn A).v(), 2);
    let _: u32 = x;
    assert_eq!(format!("{:?}", Box::new([1, 2]) as Box<[i32]>), "[1, 2]");
    assert_eq!(format!("{:?}", Box::new([None, Some(1.5)]) as Box<dyn Debug>), "[None, Some(1.5)]");
    let _ = Box::new([]) as Box<[i64]>;
    let _ = Box::new(None) as Box<Option<i64>>;
}
