trait Lend {
    type Item<T>;
}
fn f<L: Lend, U: ?Sized>(_: &L::Item<U>) {} //~ ERROR

fn main() {}
