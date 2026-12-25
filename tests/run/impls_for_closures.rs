// An impl for `&dyn Fn(X)` beside one for `&dyn Fn(&X)`: no type is for both, as the second binds its lifetime itself.
trait Kind { fn kind(&self) -> u8; }
impl<X, R> Kind for &dyn Fn(X) -> R { fn kind(&self) -> u8 { 1 } }
impl<X, R> Kind for &dyn Fn(&X) -> R { fn kind(&self) -> u8 { 2 } }

trait Order { fn order(&self) -> u8; }
impl<X, R> Order for &dyn Fn(&X) -> R { fn order(&self) -> u8 { 2 } }
impl<X, R> Order for &dyn Fn(X) -> R { fn order(&self) -> u8 { 1 } }

trait Two { fn two(&self) -> u8; }
impl<X, Y, R> Two for &dyn Fn(X, Y) -> R { fn two(&self) -> u8 { 1 } }
impl<X, Y, R> Two for &dyn Fn(&X, Y) -> R { fn two(&self) -> u8 { 2 } }

fn main() {
    let a: &dyn Fn(u8) -> u8 = &|x| x;
    let b: &dyn Fn(&u8) -> u8 = &|x| *x;
    println!("{} {} {} {}", a.kind(), b.kind(), a.order(), b.order());
    let c: &dyn Fn(u8, &'static u8) -> u8 = &|x, _| x;
    let d: &dyn Fn(&u8, u8) -> u8 = &|x, _| *x;
    println!("{} {}", c.two(), d.two());
}
