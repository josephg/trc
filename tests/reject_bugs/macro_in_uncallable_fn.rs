// The type of `made` has no size, so nobody can call it, but the macro has to exist.
trait Made {
    fn made() -> Self;
}
trait Has {
    type Output;
}
impl<T> Made for dyn Has<Output = T>
where
    Self: Sized,
{
    fn made() -> Self {
        nothing!() //~ ERROR cannot find macro `nothing` in this scope
    }
}

fn main() {}
