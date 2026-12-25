trait Lend {
    type Item<T>;
}
fn f<L: Lend>(_: L::Item<str>) {} //~ ERROR

fn main() {}
