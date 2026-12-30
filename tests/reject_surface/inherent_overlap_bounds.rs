struct Sweet<X>(X);
pub trait Sugar {}
pub trait Fruit {}
impl<T: Sugar> Sweet<T> { fn dummy(&self) {} } //~ ERROR
impl<T: Fruit> Sweet<T> { fn dummy(&self) {} }
struct Cake<X>(X);
impl<T: Sugar> Cake<T> { const C: u8 = 1; } //~ ERROR
impl<U: Sugar> Cake<Box<U>> { const C: u8 = 1; }
fn main() {}
trait Own { type Kind; }
impl<T: Own<Kind = ()>> Sweet<Vec<T>> { fn which(&self) {} } //~ ERROR
impl<T: Own<Kind = u8>> Sweet<Vec<T>> { fn which(&self) {} }
