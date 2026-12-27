// Types that must have a size, within the bounds of traits and fns.
struct S<T>(T);

trait InItem {
    type B: Iterator<Item = S<Self>>;
}

trait InWhere
where
    S<Self>: Clone,
{
}

trait InMethodBound {
    fn f<X>()
    where
        X: Iterator<Item = S<Self>>;
}

trait InResult {
    fn f(&self) -> impl Iterator<Item = Option<Self>>;
}

trait InObject {
    fn f(&self, x: &dyn Fn(Option<Self>));
}

trait InPointer {
    fn f(&self, x: fn(Option<Self>));
}

trait InBox {
    fn f(&self) -> Box<dyn Iterator<Item = Option<Self>>>;
}

trait InConst {
    const C: Option<Self>;
}

fn in_bound<T: ?Sized, I: Iterator<Item = S<T>>>(_: I) {}

fn in_where<T: ?Sized>()
where
    Option<T>: Clone,
{
}

fn in_impl<T: ?Sized>(_: impl Iterator<Item = Vec<T>>) {}

struct InStruct<T: ?Sized, I: Iterator<Item = S<T>>>(I, Box<T>);

// These are right.
trait Right: Sized {
    type B: Iterator<Item = S<Self>>;
    fn f(&self) -> impl Iterator<Item = Option<Self>>;
}
trait RightAsWell {
    type B: std::ops::Deref<Target = Self>;
    fn f(&self) -> Box<dyn Iterator<Item = Option<Self>>>
    where
        Self: Sized;
    fn g(&self, x: Box<dyn Fn(&Self) -> Option<&Self>>);
    fn h(&self, x: fn(Self));
}

fn main() {}
