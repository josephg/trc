#![allow(dead_code)]
// Associated types that need those of impls further down, also in bounds.
use std::any::type_name;
trait Kind { type K; type Next; }
trait Of { type X; }
struct Wrap<T>(T);
struct Few<T>(T);
struct Out;
impl Kind for Out { type K = <Wrap<String> as Of>::X; type Next = Few<<Few<Vec<String>> as Kind>::Next>; }
impl<T: Kind<K = u8>> Of for Wrap<T> { type X = (T, T::Next); }
impl<T: Kind> Of for Few<T> where T::Next: Kind<K = i8> { type X = Vec<T::Next>; }
impl<T: Kind> Kind for Vec<T> { type K = T::K; type Next = Few<T::Next>; }
impl<T: Kind> Kind for Few<T> { type K = (T::K, <Few<String> as Of>::X); type Next = [T::Next; 2]; }
impl Kind for String { type K = u8; type Next = &'static str; }
impl Kind for &'static str { type K = i8; type Next = (); }
/// As in proptest.
mod tried {
    pub trait Tree { type Value; }
    pub trait Strategy { type Tree: Tree<Value = Self::Value>; type Value; }
    impl<'a, S: Strategy + ?Sized> Strategy for &'a S { type Tree = S::Tree; type Value = S::Value; }
    pub struct Rx<T>(Box<dyn Tree<Value = T>>);
    impl<T> Tree for Rx<T> { type Value = T; }
    impl Strategy for str { type Tree = Rx<String>; type Value = String; }
    pub struct VecS<T: Strategy> { pub element: T }
    pub struct VecT<T: Tree> { l: Vec<T> }
    impl<T: Strategy> Strategy for VecS<T> { type Tree = VecT<T::Tree>; type Value = Vec<T::Value>; }
    impl<T: Tree> Tree for VecT<T> { type Value = Vec<T::Value>; }
    pub struct TupT<T> { t: T }
    impl<A: Strategy, B: Strategy> Strategy for (A, B) { type Tree = TupT<(A::Tree, B::Tree)>; type Value = (A::Value, B::Value); }
    impl<A: Tree, B: Tree> Tree for TupT<(A, B)> { type Value = (A::Value, B::Value); }
    pub struct Any(());
    impl Strategy for Any { type Tree = BoolT; type Value = bool; }
    pub struct BoolT;
    impl Tree for BoolT { type Value = bool; }
    pub trait MapFn<T> { type Output; }
    pub struct Map<S, F> { pub source: S, pub fun: F }
    impl<S: Strategy, F: MapFn<S::Value>> Strategy for Map<S, F> { type Tree = Map<S::Tree, F>; type Value = F::Output; }
    impl<S: Tree, F: MapFn<S::Value>> Tree for Map<S, F> { type Value = F::Output; }
    impl<I, O> MapFn<I> for fn(I) -> O { type Output = O; }
    pub trait Arbitrary: Sized { fn arbitrary() -> Self::Strategy; type Strategy: Strategy<Value = Self>; }
    pub type StrategyFor<A> = <A as Arbitrary>::Strategy;
    pub fn any<A: Arbitrary>() -> StrategyFor<A> { A::arbitrary() }
    impl Arbitrary for bool { type Strategy = Any; fn arbitrary() -> Any { Any(()) } }
    impl<T0: Arbitrary, T1: Arbitrary> Arbitrary for (T0, T1) { type Strategy = (T0::Strategy, T1::Strategy); fn arbitrary() -> Self::Strategy { (T0::arbitrary(), T1::arbitrary()) } }
    impl<A: Arbitrary> Arbitrary for Vec<A> { type Strategy = VecS<A::Strategy>; fn arbitrary() -> Self::Strategy { VecS { element: A::arbitrary() } } }
    pub type SMapped<I, O> = Map<StrategyFor<I>, fn(I) -> O>;
    pub struct Out {}
    impl Arbitrary for Out { type Strategy = SMapped<(bool, Vec<String>), Self>; fn arbitrary() -> Self::Strategy { Map { source: any::<(bool, Vec<String>)>(), fun: |_| Out {} } } }
    impl Arbitrary for String { type Strategy = &'static str; fn arbitrary() -> &'static str { "any" } }
}
use tried::any;
fn is<T: ?Sized>() { println!("{}", type_name::<T>()); }
fn show<T: Kind>() { is::<T::K>(); is::<T::Next>(); }
fn main() {
    println!("{}", any::<Vec<String>>().element);
    let m = any::<tried::Out>(); println!("{} {}", m.source.1.element, std::mem::size_of_val(&m));
    show::<Out>(); show::<Vec<String>>(); show::<Few<Vec<String>>>(); show::<String>();
    is::<<Wrap<String> as Of>::X>(); is::<<Few<String> as Of>::X>();
}
