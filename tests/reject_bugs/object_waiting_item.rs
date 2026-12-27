// What an associated type is waits for a type that was taken for an object. That bound has the number of the
// associated type, with which the table of traits was read: here there is no such trait.
// Associated types with greater numbers than any trait has: 16 for each trait.
macro_rules! traits {
    ($($m:ident)*) => {
        $(pub mod $m {
            pub trait Many { type A; type B; type C; type D; type E; type F; type G; type H; type I; type J; type K; type L; type M; type N; type O; type P; }
        })*
    };
}
macro_rules! groups {
    ($($m:ident)*) => { $(pub mod $m { traits! { a b c d e f g h i j k l m n o p } })* };
}
groups! { a b c d e f g h i j k l m n o p q r s t u v w x y z }
trait Big {
    type Last;
}
trait Show {}
fn see<X: ?Sized + Big>(_: &X) -> X::Last {
    loop {}
}
fn make<X>() -> X {
    loop {}
}
fn main() {
    let x = make();
    let _b: &dyn Show = &x;
    let _y = see(&x);
}
