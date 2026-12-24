// An impl that needs what it proves is none; another may do.
trait Impossible {}
trait Super { fn up(&self) -> i32 { 1 } }
trait Trait: Super { fn me(&self) -> i32 { 2 } }
impl<F: ?Sized + Impossible> Trait for F {}
impl<T: ?Sized + Trait + Impossible> Super for T {}
struct A;
impl Trait for A where A: Super {}
impl Super for A {}
fn sup<T: Super>(t: &T) -> i32 { t.up() }
fn tra<T: Trait>(t: &T) -> i32 { t.me() + t.up() }
// Whether impls overlap may depend on associated types that are known only then.
trait Foo<P> { fn foo(&self) -> u8; }
trait Bar { type Output: 'static; }
impl Foo<i32> for i32 { fn foo(&self) -> u8 { 3 } }
impl<X: Bar> Foo<X::Output> for X { fn foo(&self) -> u8 { 4 } }
impl Bar for i32 { type Output = u32; }
trait Mirror { type Image: ?Sized; }
impl<T: ?Sized> Mirror for T { type Image = T; }
trait IsU32 {} impl IsU32 for u32 {}
trait Baz {}
impl<U: Mirror, V: Mirror<Image = L>, L: Mirror<Image = U>> Baz for V where U::Image: IsU32 {}
trait Name { fn name() -> &'static str; }
impl Name for u64 { fn name() -> &'static str { "u64" } }
impl<T: Baz> Name for T { fn name() -> &'static str { "baz" } }
fn main() {
    println!("{} {}", sup(&A), tra(&A));
    println!("{} {}", <i32 as Foo<i32>>::foo(&1), <i32 as Foo<u32>>::foo(&1));
    println!("{} {}", <u64 as Name>::name(), <u32 as Name>::name());
}
