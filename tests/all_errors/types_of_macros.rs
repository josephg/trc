// A macro that stands for a type is expanded again whenever the declaration around it is read, to another place. So a
// wrong type in it cannot be put out of the way there: that never ended.
macro_rules! missing {
    ($name:ident) => {
        $name
    };
}
struct Held {
    good: missing!(u8),
    lost: missing!(Lost),
}
struct Within(Vec<missing!(Gone)>);
type Alias = missing!(Off);
fn main() {}
