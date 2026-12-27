// The bound of `Rec` holds for `'static` only, and `Field` uses it for any lifetime.
trait Tr {}
impl Tr for &'static u8 {}
struct Rec<'a>(&'a u8)
where
    &'a u8: Tr;
struct Field<'a>(Rec<'a>); //~ ERROR incompatible lifetime on type

fn main() {}
