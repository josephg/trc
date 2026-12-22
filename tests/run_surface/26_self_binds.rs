// `Self` in structs, `for<'a>` in impls, constraints on associated types with parameters.
struct Node<'a, T> { v: T, next: Option<&'a Self> }
enum Tree<T: Copy> { Leaf(T), Pair([*const Self; 2]) }
struct Plain { me: *const Self }
struct Z<T>(T);
impl<T> Z<T> where for<'a> &'a T: Copy { pub fn eqs(&self) -> bool { true } }
trait F { type O<T>; fn mk<T>(t: T) -> Self::O<T>; } struct A; impl F for A { type O<T> = (T, u8); fn mk<T>(t: T) -> (T, u8) { (t, 9) } }
fn f<X: F<O<i32> = (i32, u8)>>() -> u8 { let a: (i32, u8) = X::mk(1i32); a.1 }
trait B { type U<const C: i32>; fn u() -> Self::U<3>; } impl B for A { type U<const C: i32> = [u8; 2]; fn u() -> [u8; 2] { [1, 2] } }
fn g<X: B<U<3> = [u8; 2]>>() -> u8 { X::u()[1] }
fn main() {
    let a = Node { v: 1, next: None }; let b = Node { v: 2, next: Some(&a) };
    assert!(b.next.unwrap().v + b.v == 3);
    let l = Tree::Leaf(5); let t = Tree::Pair([&l, &l]);
    if let Tree::Pair([x, _]) = t { unsafe { assert!(matches!(*x, Tree::Leaf(5))); } }
    let p = Plain { me: std::ptr::null() }; assert!(p.me.is_null());
    assert!(Z(3).eqs() && f::<A>() == 9 && g::<A>() == 2);
}
