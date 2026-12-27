// Methods that are there but for a bound, or that a trait has.
struct Pair<T>(T);
impl<T: Clone> Clone for Pair<T> {
    fn clone(&self) -> Self {
        Pair(self.0.clone())
    }
}
#[derive(Clone)]
struct Derived<T>(T);
struct Not;
struct Several<T>(T);
impl<T> Several<T> where T: Copy, T: Default {
    fn both(&self) {}
}
trait Go { fn go(&self); }
impl<T> Go for Several<T> where T: Copy + Default {
    fn go(&self) {}
}
fn bounds(pair: Pair<Not>, derived: Derived<Not>, several: Several<Not>, strings: Several<String>) {
    let _ = pair.clone();
    let _ = derived.clone();
    several.both();
    strings.go();
}

struct Plain;
fn of_library(plain: Plain, list: Vec<Plain>) {
    plain.to_string();
    plain.map(|x: u8| x);
    plain.cmp(&Plain);
    plain.into_iter();
    let _ = Plain::default();
    let mut list = list;
    list.dedup();
}

trait One { fn same(&self); }
trait Two { fn same(&self); }
fn of_parameters<T, U: Copy>(t: T, u: &U, v: impl Copy) {
    t.clone();
    u.cmp(u);
    t.same();
    v.same();
    Plain.same();
}
trait Below { fn below(&self) { self.go(); } }
trait With: Clone { fn with(&self) { self.go(); } }

mod inner {
    pub trait Hidden { fn hidden(&self) {} }
    impl Hidden for u8 {}
    trait Closed { fn closed(&self) {} }
    impl Closed for u8 {}
    pub struct Private;
    impl Private { fn private(&self) {} }
}
fn outside(file: std::fs::File) {
    1u8.hidden();
    1u8.closed();
    inner::Private.private();
    let mut file = file;
    file.write(b"a");
    Some(1u8).len();
}

fn main() {}
