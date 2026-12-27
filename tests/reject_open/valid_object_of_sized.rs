// There is no object of `Sized`, but behind a `for<..>` rustc does not ask.
fn f()
where
    for<'a> (dyn Sized + 'a): Sized,
{
}

fn main() {}
