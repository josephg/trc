trait Trait { type Assoc<T: Trait>; }
struct Over;
impl Trait for Over { type Assoc<T: Trait> = <T as Trait>::Assoc<Over>; }
trait Overlap<T, W> {}
impl<T: Trait, U: Copy> Overlap<T::Assoc<T>, U> for T {}
impl<U> Overlap<u32, U> for Over {}
fn main() {}
