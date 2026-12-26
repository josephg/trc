// What stands behind a wrong type that a macro made is looked at as well.
macro_rules! missing {
    ($name:ident) => {
        $name
    };
}
struct Held {
    first: missing!(Lost),
    second: Gone,
    third: Vec<missing!(Off)>,
}
fn takes(a: missing!(Away), b: Nowhere) -> missing!(Nothing) {}
impl Held {
    fn of(&self, a: missing!(Lost2)) -> Lost3 {}
}
type Alias = missing!(Lost4);
fn main() {}
