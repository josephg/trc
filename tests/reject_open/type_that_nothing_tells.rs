enum Expr<V> {
    Let(Box<Expr<V>>, Option<V>),
}
fn add<V>(_: Expr<V>, _: Expr<V>) -> Expr<V> {
    loop {}
}
fn main() {
    let _ex = |x| add(x, loop {}); //~ ERROR
}
