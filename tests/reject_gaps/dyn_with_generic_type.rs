// A trait whose associated type has parameters has no objects, also where the type is given.
trait Lend {
    type Item<'a>;
}

fn take<'a>(_: Box<dyn Lend<Item<'a> = &'a ()>>) {} //~ ERROR

fn main() {}
