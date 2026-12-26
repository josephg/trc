// May another crate add an impl for a raw pointer? Tables were asked with the number of the pointer, which is none of theirs: found by tests/asserts.sh, as a crash only now and then.
trait Local {}
impl Local for u8 {}
trait Foreign { fn n(&self) -> u8; }
impl<T: Local> Foreign for T { fn n(&self) -> u8 { 3 } }
impl Foreign for *const u8 { fn n(&self) -> u8 { 4 } }
trait Of<T> { fn of(&self) -> u8; }
impl<T: Local> Of<T> for u8 { fn of(&self) -> u8 { 5 } }
impl Of<*const u16> for u8 { fn of(&self) -> u8 { 6 } }

fn main() {
    println!("{} {} {}", 1u8.n(), (&raw const *&5u8).n(), Of::<*const u16>::of(&1) + Of::<u8>::of(&1));
}
