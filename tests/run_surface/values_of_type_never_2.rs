// What a place of type `!` gives: to read it ends the way, to name it does not.
#![allow(unreachable_code, dead_code)]
fn read(x: *const !) -> ! {
    unsafe { *x }
}
fn bound(x: *const !) -> ! {
    unsafe {
        let _y = *x;
    }
}
fn empty(x: *const !) -> u8 {
    unsafe { match *x {} }
}
fn only_named(x: *const !) -> u8 {
    unsafe {
        let _ = *x;
        let _: ! = *x;
        let _r = &raw const *x;
        match *x {
            _ => {}
        }
        if let _ = *x {}
    }
    3
}
fn taken_apart(r: Result<u8, !>) -> u8 {
    let Ok(v) = r;
    v
}
fn behind(r: &Result<u8, !>) -> u8 {
    match r {
        Ok(v) => *v,
        Err(e) => *e,
    }
}
fn with_arm(r: Result<u8, !>) -> u8 {
    match r {
        Ok(v) => v,
        Err(e) => match e {
            _ => 3,
        },
    }
}
struct P<T>(T);
impl<T> P<T> {
    const NEVER: ! = panic!();
    fn needs(x: bool) -> u8 {
        if x { const { 4 } } else { 5 }
    }
}
fn main() {
    let x = 1u8;
    assert_eq!(only_named(&x as *const u8 as *const !), 3);
    assert_eq!((taken_apart(Ok(1)), behind(&Ok(2)), with_arm(Ok(3))), (1, 2, 3));
    assert_eq!((P::<u8>::needs(true), P::<u8>::needs(false)), (4, 5));
}
